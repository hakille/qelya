import React from 'react';
import { Table2 } from 'lucide-react';

export interface DataTable {
  caption: string;
  columns: string[];
  rows: string[][];
  highlight_row?: number | null;
}

export interface DataTableViewProps {
  data: DataTable;
}

function looksNumeric(cell: string): boolean {
  const trimmed = cell.trim();
  if (!trimmed) return false;
  return /^[+-]?\d[\d\s.,:%€$£¥°"'-]*$/.test(trimmed);
}

export const DataTableView: React.FC<DataTableViewProps> = ({ data }) => {
  if (data.columns.length === 0) {
    return null;
  }

  return (
    <section className="dt-card" id="primitive-data-table" aria-label={data.caption}>
      <div className="dt-header">
        <div className="dt-caption-wrap">
          <Table2 size={13} className="dt-caption-icon" aria-hidden="true" />
          <span className="dt-caption">{data.caption}</span>
        </div>
        <span className="dt-row-count tabular-nums">
          {data.rows.length} {data.rows.length > 1 ? 'lignes' : 'ligne'}
        </span>
      </div>

      <div className="dt-scroll" role="region" aria-label={data.caption} tabIndex={0}>
        <table className="dt-table">
          <thead>
            <tr className="dt-head-row">
              {data.columns.map((col, colIdx) => (
                <th
                  key={`${col}-${colIdx}`}
                  scope="col"
                  className={`dt-th ${colIdx === 0 ? 'dt-th--lead' : ''}`}
                >
                  {col}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {data.rows.map((row, rowIdx) => {
              const isHighlighted =
                typeof data.highlight_row === 'number' && data.highlight_row === rowIdx;
              return (
                <tr
                  key={rowIdx}
                  className={`dt-row ${isHighlighted ? 'dt-row--highlight' : ''}`}
                >
                  {data.columns.map((_, colIdx) => {
                    const cell = row[colIdx] ?? '—';
                    const isNum = looksNumeric(cell);
                    return (
                      <td
                        key={colIdx}
                        className={`dt-td tabular-nums ${colIdx === 0 ? 'dt-td--lead' : ''} ${
                          isNum ? 'dt-td--num' : ''
                        }`}
                      >
                        {cell}
                      </td>
                    );
                  })}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </section>
  );
};
