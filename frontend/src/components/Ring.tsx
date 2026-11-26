export function Ring(props: {
  value: number;
  size?: number;
  stroke?: number;
  class?: string;
}) {
  const size = () => props.size ?? 46;
  const stroke = () => props.stroke ?? 4;
  const r = () => size() / 2 - stroke() / 2 - 1;
  const c = () => 2 * Math.PI * r();
  const offset = () => c() * (1 - Math.max(0, Math.min(100, props.value)) / 100);
  const cx = () => size() / 2;

  return (
    <svg class={`ring ${props.class ?? ''}`} width={size()} height={size()}>
      <circle class="ring-bg" cx={cx()} cy={cx()} r={r()} stroke-width={stroke()} />
      <circle
        class="ring-val"
        cx={cx()}
        cy={cx()}
        r={r()}
        stroke-width={stroke()}
        stroke-dasharray={String(c())}
        stroke-dashoffset={String(offset())}
      />
    </svg>
  );
}
