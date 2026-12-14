import { Fragment, type ReactNode } from "react";
import {
  Button,
  CheckboxField,
  Field as FieldWrap,
  Row,
  SliderField,
  TextField,
  TextInput,
} from "../ui/kit";
import { fmtHms, parseHms } from "../time";

export type Field =
  | { kind: "info"; label: string; text: string }
  | { kind: "text"; label: string; value: string; disabled?: boolean; commit?: (v: string) => void }
  | { kind: "time"; label: string; value: number; disabled?: boolean; commit?: (v: number) => void }
  | {
      kind: "slider";
      label: string;
      value: number;
      min: number;
      max: number;
      step: number;
      disabled?: boolean;
      commit?: (v: number) => void;
    }
  | { kind: "check"; label: string; value: boolean; disabled?: boolean; commit?: (v: boolean) => void }
  | { kind: "buttons"; items: { label: string; disabled?: boolean; onClick: () => void }[] }
  | { kind: "custom"; node: ReactNode };

export function renderField(f: Field, i: number): ReactNode {
  switch (f.kind) {
    case "info":
      return <TextField key={i} label={f.label} value={f.text} disabled />;
    case "text":
      return (
        <FieldWrap key={i} label={f.label}>
          <TextInput
            key={`${i}-${f.value}`}
            defaultValue={f.value}
            disabled={f.disabled}
            onBlur={(e) => f.commit?.(e.target.value)}
          />
        </FieldWrap>
      );
    case "time":
      return (
        <FieldWrap key={i} label={f.label}>
          <TextInput
            key={`${i}-${f.value}`}
            defaultValue={fmtHms(f.value)}
            disabled={f.disabled}
            onBlur={(e) => {
              const parsed = parseHms(e.target.value);
              if (parsed !== null) f.commit?.(parsed);
            }}
          />
        </FieldWrap>
      );
    case "slider":
      return (
        <SliderField
          key={i}
          label={f.label}
          value={f.value}
          min={f.min}
          max={f.max}
          step={f.step}
          disabled={f.disabled}
          onChange={(v) => f.commit?.(v)}
        />
      );
    case "check":
      return (
        <CheckboxField
          key={i}
          label={f.label}
          checked={f.value}
          disabled={f.disabled}
          onChange={(v) => f.commit?.(v)}
        />
      );
    case "buttons":
      return (
        <Row key={i}>
          {f.items.map((b, j) => (
            <Button key={j} disabled={b.disabled} onClick={b.onClick}>
              {b.label}
            </Button>
          ))}
        </Row>
      );
    case "custom":
      return <Fragment key={i}>{f.node}</Fragment>;
  }
}
