//! Menyusun kiriman SSE menjadi satu giliran yang utuh.

use std::collections::BTreeMap;

use anyhow::{Context, bail};
use serde_json::{Value, json};

use crate::{Gagal, Giliran, Panggilan, Token};

/// Satu baris yang lebih panjang dari ini tidak wajar.
const BATAS_BARIS: usize = 1024 * 1024;

/// Memotong byte menjadi isi `data:`. Potongan jaringan bisa jatuh di mana saja,
/// termasuk di tengah satu huruf.
#[derive(Default)]
pub struct Baris {
    sisa: Vec<u8>,
}

impl Baris {
    pub fn tambah(&mut self, potongan: &[u8]) -> anyhow::Result<Vec<String>> {
        self.sisa.extend_from_slice(potongan);
        let mut utuh = Vec::new();
        while let Some(i) = self.sisa.iter().position(|b| *b == b'\n') {
            let baris: Vec<u8> = self.sisa.drain(..=i).collect();
            let baris = std::str::from_utf8(&baris)?.trim_end();
            if let Some(isi) = baris.strip_prefix("data:") {
                utuh.push(isi.trim_start().to_owned());
            }
        }
        if self.sisa.len() > BATAS_BARIS {
            bail!("baris terlalu panjang");
        }
        Ok(utuh)
    }
}

#[derive(Default)]
struct Bagian {
    langkah: Value,
    teks: String,
    isian: String,
}

#[derive(Default)]
pub struct Susunan {
    bagian: BTreeMap<i64, Bagian>,
    token: Token,
    status: Option<String>,
}

impl Susunan {
    pub fn terima(&mut self, data: &str, saat_teks: &mut impl FnMut(&str)) -> Result<(), Gagal> {
        if data == "[DONE]" {
            return Ok(());
        }
        let v: Value = serde_json::from_str(data).context("kiriman tidak terbaca")?;
        let ke = v["index"].as_i64().unwrap_or(0);
        match v["event_type"].as_str().unwrap_or_default() {
            "step.start" => {
                let langkah = v["step"].clone();
                let teks = langkah["content"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c["text"].as_str())
                    .collect::<String>();
                if langkah["type"] == "model_output" && !teks.is_empty() {
                    saat_teks(&teks);
                }
                let isian = String::new();
                self.bagian.insert(
                    ke,
                    Bagian {
                        langkah,
                        teks,
                        isian,
                    },
                );
            }
            "step.delta" => {
                let b = self.bagian.entry(ke).or_default();
                let d = &v["delta"];
                match d["type"].as_str().unwrap_or_default() {
                    "text" => {
                        let teks = d["text"].as_str().unwrap_or_default();
                        b.teks.push_str(teks);
                        saat_teks(teks);
                    }
                    "arguments_delta" | "arguments" => {
                        b.isian
                            .push_str(d["arguments"].as_str().unwrap_or_default());
                    }
                    "thought_summary" => {
                        if let Some(ringkasan) = b.langkah["summary"].as_array_mut() {
                            ringkasan.push(d["content"].clone());
                        } else if b.langkah.is_object() {
                            b.langkah["summary"] = json!([d["content"]]);
                        }
                    }
                    _ => {}
                }
                // Tanda tangan wajib dikirim kembali, di langkah mana pun ia muncul.
                if b.langkah.is_object() && d["signature"].is_string() {
                    b.langkah["signature"] = d["signature"].clone();
                }
            }
            "interaction.completed" => {
                let i = &v["interaction"];
                self.status = Some(i["status"].as_str().unwrap_or_default().to_owned());
                let angka = |nama: &str| i["usage"][nama].as_i64().unwrap_or(0).max(0);
                let masuk = angka("total_input_tokens");
                self.token = Token {
                    masuk,
                    cache: angka("total_cached_tokens").min(masuk),
                    // Selisihnya sudah memuat token berpikir.
                    keluar: (angka("total_tokens") - masuk)
                        .max(angka("total_output_tokens"))
                        .max(0),
                };
            }
            "error" => {
                let kode = v["error"]["code"].as_str().unwrap_or("tanpa kode");
                return Err(Gagal::Putus(anyhow::anyhow!("galat {kode}")));
            }
            _ => {}
        }
        Ok(())
    }

    pub fn selesai(self) -> Result<Giliran, Gagal> {
        let status = self
            .status
            .context("aliran berhenti sebelum selesai")
            .map_err(Gagal::Putus)?;
        if matches!(status.as_str(), "failed" | "cancelled") {
            return Err(Gagal::Ditolak(format!("status {status}")));
        }
        let mut g = Giliran {
            token: self.token,
            terpotong: status == "incomplete",
            ..Giliran::default()
        };
        for mut b in self.bagian.into_values() {
            match b.langkah["type"].as_str().unwrap_or_default() {
                "model_output" => {
                    b.langkah["content"] = json!([{ "type": "text", "text": b.teks }]);
                    g.teks.push_str(&b.teks);
                }
                "function_call" => {
                    if !b.isian.is_empty() {
                        // Isian yang rusak menjadi kosong, lalu alatnya yang menolak.
                        b.langkah["arguments"] =
                            serde_json::from_str(&b.isian).unwrap_or_else(|_| json!({}));
                    }
                    let teks = |nama: &str| b.langkah[nama].as_str().unwrap_or_default().to_owned();
                    g.panggilan.push(Panggilan {
                        id: teks("id"),
                        nama: teks("name"),
                        isian: b.langkah["arguments"].clone(),
                    });
                }
                _ => {}
            }
            g.langkah.push(b.langkah);
        }
        Ok(g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn susun(kiriman: &[&str]) -> (Result<Giliran, Gagal>, String) {
        let mut s = Susunan::default();
        let mut mengalir = String::new();
        for k in kiriman {
            if let Err(g) = s.terima(k, &mut |t| mengalir.push_str(t)) {
                return (Err(g), mengalir);
            }
        }
        (s.selesai(), mengalir)
    }

    #[test]
    fn huruf_yang_terpotong_disambung() {
        let mut b = Baris::default();
        let isi = "event: x\r\ndata: kosé\r\n\r\n".as_bytes();
        let mut utuh = Vec::new();
        for byte in isi {
            utuh.extend(b.tambah(&[*byte]).expect("baris"));
        }
        assert_eq!(utuh, ["kosé"]);
    }

    #[test]
    fn panggilan_alat_dan_tanda_tangannya_utuh() {
        let (g, _) = susun(&[
            r#"{"index":0,"step":{"type":"thought"},"event_type":"step.start"}"#,
            r#"{"index":0,"delta":{"type":"thought_signature","signature":"ttd"},"event_type":"step.delta"}"#,
            r#"{"index":1,"step":{"type":"function_call","id":"p1","name":"cari","arguments":{}},"event_type":"step.start"}"#,
            r#"{"index":1,"delta":{"type":"arguments_delta","arguments":"{\"kamar\":"},"event_type":"step.delta"}"#,
            r#"{"index":1,"delta":{"type":"arguments_delta","arguments":"\"102\"}"},"event_type":"step.delta"}"#,
            r#"{"interaction":{"status":"requires_action","usage":{"total_tokens":130,"total_input_tokens":100,"total_cached_tokens":40,"total_output_tokens":10,"total_thought_tokens":20}},"event_type":"interaction.completed"}"#,
            "[DONE]",
        ]);
        let g = g.expect("giliran");
        assert_eq!(g.langkah[0], json!({"type":"thought","signature":"ttd"}));
        assert_eq!(g.panggilan[0].nama, "cari");
        assert_eq!(g.panggilan[0].isian, json!({"kamar":"102"}));
        assert_eq!(
            g.token,
            Token {
                masuk: 100,
                cache: 40,
                keluar: 30
            }
        );
    }

    #[test]
    fn teks_mengalir_dan_tersusun() {
        let (g, mengalir) = susun(&[
            r#"{"index":0,"step":{"type":"model_output"},"event_type":"step.start"}"#,
            r#"{"index":0,"delta":{"type":"text","text":"Ada "},"event_type":"step.delta"}"#,
            r#"{"index":0,"delta":{"type":"text","text":"dua."},"event_type":"step.delta"}"#,
            r#"{"interaction":{"status":"incomplete"},"event_type":"interaction.completed"}"#,
        ]);
        let g = g.expect("giliran");
        assert_eq!(
            (g.teks.as_str(), mengalir.as_str()),
            ("Ada dua.", "Ada dua.")
        );
        assert!(g.terpotong);
    }

    #[test]
    fn galat_di_tengah_aliran_tidak_menjadi_jawaban() {
        let (g, _) = susun(&[r#"{"event_type":"error","error":{"code":"gateway_timeout"}}"#]);
        assert!(matches!(g, Err(Gagal::Putus(_))));
    }
}
