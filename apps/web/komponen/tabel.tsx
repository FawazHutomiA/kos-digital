/** Tabel yang bisa digeser ke samping di layar sempit, juga dengan papan ketik. */
export function Tabel({
  judul,
  kolom,
  angka = [],
  children,
}: {
  judul: string;
  kolom: string[];
  /** Letak kolom yang berisi angka, supaya rata kanan. */
  angka?: number[];
  children: React.ReactNode;
}) {
  return (
    <div className="min-w-0">
      {kolom.length > 4 && (
        <p className="mb-2 text-redam sm:hidden">Geser tabel ke samping untuk melihat semua kolom.</p>
      )}
      {/* biome-ignore lint/a11y/noNoninteractiveTabindex: bagian yang bisa digeser harus bisa difokus. */}
      <section aria-label={judul} tabIndex={0} className="overflow-x-auto rounded-xl border border-garis bg-kertas">
        <table className="w-full border-collapse text-left">
          <caption className="sr-only">{judul}</caption>
          <thead>
            <tr className="border-garis border-b">
              {kolom.map((k, i) => (
                <th
                  key={k}
                  scope="col"
                  className={`whitespace-nowrap px-3 py-3 sm:px-4 text-redam ${angka.includes(i) ? 'text-right' : ''}`}
                >
                  {k}
                </th>
              ))}
            </tr>
          </thead>
          <tbody className="divide-y divide-garis [&>tr:last-child]:border-b-0">{children}</tbody>
        </table>
      </section>
    </div>
  );
}

export function Sel({ angka = false, children }: { angka?: boolean; children: React.ReactNode }) {
  return <td className={`px-3 py-3 sm:px-4 align-top ${angka ? 'whitespace-nowrap text-right' : ''}`}>{children}</td>;
}

export function KepalaBaris({ children }: { children: React.ReactNode }) {
  return (
    <th scope="row" className="min-w-28 break-words px-3 py-3 sm:px-4 align-top font-semibold">
      {children}
    </th>
  );
}
