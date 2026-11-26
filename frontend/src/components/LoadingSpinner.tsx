export function LoadingSpinner(props: { center?: boolean }) {
  return (
    <div class={props.center ? 'loading-box' : undefined}>
      <div class="spin" />
    </div>
  );
}
