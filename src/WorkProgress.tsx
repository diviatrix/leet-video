interface Props {
  label: string;
  value: number;
  max?: number;
}

export default function WorkProgress({ label, value, max = 100 }: Props) {
  return (
    <div className="work-progress">
      <span className="dim">{label}</span>
      <progress className="progress-bar" value={value} max={max} />
    </div>
  );
}
