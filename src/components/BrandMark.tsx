export function BrandMark({ className = "h-8 w-8" }: { className?: string }) {
  return (
    <div className={`${className} grid place-items-center rounded-xl bg-ink text-canvas shadow-glow`}>
      <svg viewBox="0 0 28 28" className="h-5 w-5" fill="none" aria-hidden="true">
        <path d="M14 3.2 24 21H4L14 3.2Z" stroke="currentColor" strokeWidth="2.2" strokeLinejoin="round" />
        <path d="m9.6 15.2 4.4 5.9 4.5-5.9" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" />
      </svg>
    </div>
  );
}
