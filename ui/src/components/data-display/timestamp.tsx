const absoluteTimeFormatter = new Intl.DateTimeFormat(undefined, {
  dateStyle: 'medium',
  timeStyle: 'medium',
});

function formatAbsoluteTime(value: string): string | null {
  const date = new Date(value);
  return Number.isNaN(date.getTime())
    ? null
    : absoluteTimeFormatter.format(date);
}

/** Shows a relative time with the exact time on hover, or both when detailed. */
export default function Timestamp({
  value,
  relative,
  detailed = false,
}: {
  value: string;
  relative: string;
  detailed?: boolean;
}) {
  const absolute = formatAbsoluteTime(value);

  if (!absolute) {
    return <span>{relative}</span>;
  }

  return (
    <time dateTime={value} title={absolute}>
      {detailed ? `${absolute} (${relative})` : relative}
    </time>
  );
}
