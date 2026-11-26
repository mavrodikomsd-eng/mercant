export function ProgressBar(props: {
  value: number;
  variant?: 'gold' | 'green' | 'red' | 'plain';
  large?: boolean;
  class?: string;
}) {
  const clamped = () => Math.max(0, Math.min(100, props.value));
  const variant = () => props.variant ?? 'gold';
  return (
    <div class={`bar ${props.large ? 'bar-lg' : ''} ${props.class ?? ''}`}>
      <div
        class={`bar-fill ${variant() !== 'gold' ? variant() : ''}`}
        style={{ width: `${clamped()}%` }}
      />
    </div>
  );
}
