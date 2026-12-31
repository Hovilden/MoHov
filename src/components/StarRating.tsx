import { useState } from "react";
import { Star } from "@keyline-icons/react";
import { Star as StarFill } from "@keyline-icons/react/fill";

interface StarRatingProps {
  value?: number | null;
  onChange?: (value: number) => void;
  size?: number;
  /** Número máximo de estrellas (por defecto 10). */
  max?: number;
  readOnly?: boolean;
  /** Muestra un botón «0» para calificar con cero estrellas. */
  allowZero?: boolean;
  label?: string;
}

/** Selector de 0 a N estrellas (por defecto 0–10). */
export function StarRating({ value, onChange, size = 20, max = 10, readOnly = false, allowZero = false, label }: StarRatingProps) {
  const current = value ?? 0;
  const [hover, setHover] = useState<number | null>(null);
  const shown = hover ?? current;
  const interactive = !readOnly && !!onChange;
  const stars = Array.from({ length: max }, (_, i) => i + 1);

  return (
    <div
      className={`star-rating ${interactive ? "is-interactive" : ""} ${readOnly ? "is-readonly" : ""} ${max > 5 ? "is-ten" : ""}`}
      role={interactive ? "radiogroup" : "img"}
      aria-label={label || `Calificación ${current} de ${max} estrellas`}
      onMouseLeave={() => setHover(null)}
    >
      {allowZero && interactive && (
        <button
          type="button"
          className={`star-zero ${current === 0 ? "is-active" : ""}`}
          onClick={() => {
            setHover(null);
            onChange?.(0);
          }}
          title="0 estrellas"
          aria-label="0 estrellas"
        >
          0
        </button>
      )}
      {stars.map((n) => {
        const filled = shown >= n - 0.01;
        if (!interactive) {
          return filled ? <StarFill key={n} size={size} className="star-on" /> : <Star key={n} size={size} className="star-off" />;
        }
        return (
          <button
            key={n}
            type="button"
            className={`star-btn ${filled ? "is-on" : ""}`}
            onMouseEnter={() => setHover(n)}
            onFocus={() => setHover(n)}
            onBlur={() => setHover(null)}
            onClick={() => {
              onChange?.(n);
              setHover(null);
            }}
            role="radio"
            aria-checked={Math.round(current) === n}
            aria-label={`${n} ${n === 1 ? "estrella" : "estrellas"}`}
          >
            {filled ? <StarFill size={size} /> : <Star size={size} />}
          </button>
        );
      })}
    </div>
  );
}
