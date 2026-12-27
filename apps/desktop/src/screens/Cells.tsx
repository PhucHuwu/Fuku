// The sheets of an Excel file, before it is written.
import { t } from "../i18n";
import { useState } from "react";
import type { ShownSheet } from "../api";
import { SheetTabs } from "../ui";

/** Pixels for the width of a letter. */
const LETTER = 6.4;

export function Cells({ sheets }: { sheets: ShownSheet[] }) {
  const [chosen, setChosen] = useState(0);
  const at = Math.min(chosen, sheets.length - 1);
  const sheet = sheets[at];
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
      <SheetTabs tabs={sheets} chosen={at} onChoose={setChosen} />
    </div>
  );
}
