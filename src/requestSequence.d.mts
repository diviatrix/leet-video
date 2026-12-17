export class RequestSequence {
  begin(): number;
  current(value: number): boolean;
  invalidate(): void;
}
