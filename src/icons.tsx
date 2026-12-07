// Иконки интерфейса (инлайновый SVG — без зависимостей).

export function IconIn() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
      <path
        d="M13 2v12M8 2H4v12h4"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.8"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function IconOut() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
      <path
        d="M3 2v12M8 2h4v12H8"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.8"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function IconScissors() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
      <path
        d="M4.4 2.4l7.2 7.2M4.4 13.6l7.2-7.2"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
      />
      <circle cx="3.2" cy="13.2" r="1.7" fill="none" stroke="currentColor" strokeWidth="1.4" />
      <circle cx="3.2" cy="2.8" r="1.7" fill="none" stroke="currentColor" strokeWidth="1.4" />
    </svg>
  );
}
