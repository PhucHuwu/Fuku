// The sheets of an Excel file, before it is written.
import { t } from "../i18n";
import { useState } from "react";
import type { ShownSheet } from "../api";

/** Pixels for the width of a letter. */
const LETTER = 6.4;

export function Cells({ sheets }: { sheets: ShownSheet[] }) {
  const [chosen, setChosen] = useState(0);
  const sheet = sheets[Math.min(chosen, sheets.length - 1)];
  if (!sheet) return null;
  return (
    <div className="cells">
      <div key={sheet.name}>
        <table style={{ width: sheet.widths.reduce((sum, width) => sum + width * LETTER, 0) }}>
          <colgroup>
            {sheet.widths.map((width, at) => (
              <col key={at} style={{ width: width * LETTER }} />
            ))}
          </colgroup>
          <tbody>
            {sheet.rows.map((row, at) => (
              <tr key={at}>
                {row.map((cell, at) => (
                  <td key={at} colSpan={cell.across} rowSpan={cell.down} style={{ background: cell.fill ?? undefined, fontWeight: cell.bold ? 600 : undefined }}>
                    {cell.counted && !cell.text ? <i title={t("Công thức, Excel tự tính khi mở file")}>fx</i> : cell.text}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
        {sheet.more > 0 && <p className="muted">{t("Còn {0} dòng nữa.", sheet.more)}</p>}
      </div>
      <div className="sheets" role="tablist" aria-label="Sheet">
        {sheets.map(({ name }, at) => (
          <button key={name} className="quiet" role="tab" aria-selected={name === sheet.name} onClick={() => setChosen(at)}>
            {name}
          </button>
        ))}
      </div>
    </div>
  );
}
