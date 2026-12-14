import type {
  ButtonHTMLAttributes,
  HTMLAttributes,
  InputHTMLAttributes,
  MouseEvent,
  ReactNode,
  Ref,
  SelectHTMLAttributes,
  TextareaHTMLAttributes,
} from "react";

export function isControlClick(e: MouseEvent): boolean {
  return (
    e.target instanceof Element &&
    e.target.closest("input, button, select, textarea, label, a") !== null
  );
}

export function Row({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={className ? `row ${className}` : "row"}>{children}</div>;
}

export function Col({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={className ? `col ${className}` : "col"}>{children}</div>;
}

export function Section({ title, children }: { title?: ReactNode; children: ReactNode }) {
  return (
    <section>
      {title !== undefined && <h3>{title}</h3>}
      {children}
    </section>
  );
}

export function Panel({
  children,
  className,
  ref,
}: {
  children: ReactNode;
  className?: string;
  ref?: Ref<HTMLDivElement>;
}) {
  return (
    <div ref={ref} className={className ? `panel ${className}` : "panel"}>
      {children}
    </div>
  );
}

export function PanelHead({ children }: { children: ReactNode }) {
  return <div className="panel-head">{children}</div>;
}

export function PanelBody({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={className ? `panel-body ${className}` : "panel-body"}>{children}</div>;
}

export function Button({
  variant,
  className,
  children,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: "primary" | "recording" }) {
  const cls = [variant, className].filter(Boolean).join(" ");
  return (
    <button type="button" {...rest} className={cls || undefined}>
      {children}
    </button>
  );
}

export function IconButton({
  title,
  className,
  large,
  children,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { title: string; large?: boolean }) {
  const base = large ? "icon-btn-lg" : "icon-btn";
  const cls = [base, className].filter(Boolean).join(" ");
  return (
    <button type="button" {...rest} title={title} className={cls}>
      {children}
    </button>
  );
}

export function Notice({ kind = "bad", children }: { kind?: "bad" | "ok"; children: ReactNode }) {
  return <div className={kind}>{children}</div>;
}

export function EmptyState({ children }: { children: ReactNode }) {
  return <div className="dim pad">{children}</div>;
}

export function Label({ children }: { children: ReactNode }) {
  return <span className="field-label">{children}</span>;
}

const FIELD_CLASS = {
  field: "field",
  check: "field checkbox-field",
  radio: "radio-field",
  inline: "inline-field",
} as const;

export function Field({
  label,
  children,
  className,
  variant,
}: {
  label?: ReactNode;
  children: ReactNode;
  className?: string;
  variant?: keyof typeof FIELD_CLASS;
}) {
  const cls = [FIELD_CLASS[variant ?? "field"], className].filter(Boolean).join(" ");
  return (
    <label className={cls}>
      {label !== undefined && <Label>{label}</Label>}
      {children}
    </label>
  );
}

export function ItemRow({
  children,
  className,
  selected,
  unknown,
  disabled,
  ...rest
}: {
  children: ReactNode;
  className?: string;
  selected?: boolean;
  unknown?: boolean;
  disabled?: boolean;
} & HTMLAttributes<HTMLDivElement>) {
  const cls = ["row", className, selected ? "selected" : "", unknown ? "unknown" : "", disabled ? "disabled" : ""]
    .filter(Boolean)
    .join(" ");
  return (
    <div {...rest} className={cls}>
      {children}
    </div>
  );
}

export function TextField({
  label,
  value,
  onChange,
  type = "text",
  hint,
  disabled,
  className,
}: {
  label: string;
  value: string;
  onChange?: (v: string) => void;
  type?: string;
  hint?: string;
  disabled?: boolean;
  className?: string;
}) {
  return (
    <Field label={label} className={className}>
      <input
        type={type}
        value={value}
        disabled={disabled}
        onChange={(e) => onChange?.(e.target.value)}
      />
      {hint !== undefined && <span className="dim">{hint}</span>}
    </Field>
  );
}

export function NumberField({
  label,
  value,
  onChange,
  min,
  max,
  step,
  disabled,
}: {
  label: string;
  value: number;
  onChange?: (v: number) => void;
  min?: number;
  max?: number;
  step?: number;
  disabled?: boolean;
}) {
  return (
    <Field label={label}>
      <input
        type="number"
        value={value}
        min={min}
        max={max}
        step={step}
        disabled={disabled}
        onChange={(e) => onChange?.(Number(e.target.value) || 0)}
      />
    </Field>
  );
}

export function SelectField({
  label,
  value,
  onChange,
  options,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  options: { value: string; label: string }[];
}) {
  return (
    <Field label={label}>
      <select value={value} onChange={(e) => onChange(e.target.value)}>
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
    </Field>
  );
}

export function SliderField({
  label,
  value,
  onChange,
  min,
  max,
  step,
  disabled,
}: {
  label: string;
  value: number;
  onChange?: (v: number) => void;
  min: number;
  max: number;
  step?: number;
  disabled?: boolean;
}) {
  return (
    <Field label={label}>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        disabled={disabled}
        value={value}
        onChange={(e) => onChange?.(Number(e.target.value))}
      />
    </Field>
  );
}

export function CheckboxField({
  label,
  checked,
  onChange,
  disabled,
  children,
  className,
}: {
  label?: ReactNode;
  checked: boolean;
  onChange?: (v: boolean) => void;
  disabled?: boolean;
  children?: ReactNode;
  className?: string;
}) {
  return (
    <Field variant="check" className={className}>
      <TextInput
        type="checkbox"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange?.(e.target.checked)}
      />
      {label !== undefined && <Label>{label}</Label>}
      {children}
    </Field>
  );
}

export function Switch({
  checked,
  onChange,
  label,
  disabled,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label?: ReactNode;
  disabled?: boolean;
}) {
  return (
    <label className="switch">
      <TextInput
        type="checkbox"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span className="switch-track" />
      {label}
    </label>
  );
}

export function HotkeyButton({
  value,
  capturing,
  capturingLabel,
  emptyLabel,
  onToggle,
}: {
  value: string;
  capturing: boolean;
  capturingLabel: string;
  emptyLabel: string;
  onToggle: () => void;
}) {
  return (
    <Button variant={capturing ? "recording" : undefined} onClick={onToggle}>
      {capturing ? capturingLabel : value || emptyLabel}
    </Button>
  );
}

export function TextInput(props: InputHTMLAttributes<HTMLInputElement>) {
  return <input {...props} />;
}

export function Select(props: SelectHTMLAttributes<HTMLSelectElement>) {
  return <select {...props} />;
}

export function TextArea(props: TextareaHTMLAttributes<HTMLTextAreaElement>) {
  return <textarea {...props} />;
}
