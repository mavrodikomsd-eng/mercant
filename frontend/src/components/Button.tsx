import type { JSX } from 'solid-js';
import { Show } from 'solid-js';

export interface ButtonProps {
  variant?: 'primary' | 'soft' | 'ghost' | 'danger' | 'success';
  size?: 'md' | 'sm' | 'lg';
  block?: boolean;
  disabled?: boolean;
  /** Пульсация для «востребовать доход» и подобных готовых наград. */
  claim?: boolean;
  icon?: JSX.Element;
  onClick?: () => void;
  class?: string;
  type?: 'button' | 'submit';
  children?: JSX.Element;
}

export function Button(props: ButtonProps) {
  const variant = () => props.variant ?? 'soft';
  const size = () => props.size ?? 'md';
  return (
    <button
      type={props.type ?? 'button'}
      class={[
        'btn',
        `btn-${variant()}`,
        size() !== 'md' ? `btn-${size()}` : '',
        props.block ? 'btn-block' : '',
        props.claim ? 'btn-claim' : '',
        props.class ?? '',
      ]
        .filter(Boolean)
        .join(' ')}
      disabled={props.disabled}
      onClick={props.onClick}
    >
      <Show when={props.icon}>{props.icon}</Show>
      {props.children}
    </button>
  );
}

// Псевдонимы для совместимости со старым кодом
export const PrimaryButton = (p: ButtonProps) => <Button {...p} variant="primary" />;
export const SecondaryButton = (p: ButtonProps) => <Button {...p} variant="soft" />;
export const DangerButton = (p: ButtonProps) => <Button {...p} variant="danger" />;
export const GhostButton = (p: ButtonProps) => <Button {...p} variant="ghost" />;
export const IconButton = (p: ButtonProps) => <Button {...p} variant="ghost" />;
