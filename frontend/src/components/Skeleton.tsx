export function Skeleton(props: { w?: string; h?: string; r?: string; class?: string }) {
  return (
    <div
      class={`sk ${props.class ?? ''}`}
      style={{
        width: props.w ?? '100%',
        height: props.h ?? '16px',
        'border-radius': props.r ?? '10px',
      }}
    />
  );
}

/** Скелетон списка рядов с иконкой-кружком. */
export function RowsSkeleton(props: { rows?: number }) {
  const rows = () => props.rows ?? 4;
  return (
    <div class="card">
      {Array.from({ length: rows() }, (_, i) => (
        <div class="row" style={{ 'border-bottom': i === rows() - 1 ? 'none' : undefined }}>
          <div class="sk" style={{ width: '38px', height: '38px', 'border-radius': '12px' }} />
          <div class="grow" style={{ display: 'grid', gap: '7px' }}>
            <Skeleton w="55%" h="13px" />
            <Skeleton w="30%" h="11px" />
          </div>
        </div>
      ))}
    </div>
  );
}
