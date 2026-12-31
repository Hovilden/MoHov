import { useEffect, useState, type ReactNode } from "react";
import { assetUrl } from "../lib/api";

export function imageSrc(path?: string | null, version?: number | string | null): string {
  if (!path) return "";
  if (/^https?:\/\//i.test(path)) return path;
  return assetUrl(path, version);
}

interface SmartImageProps {
  src?: string | null;
  version?: number | string | null;
  alt: string;
  className?: string;
  fallback: ReactNode;
  eager?: boolean;
}

export function SmartImage({ src, version, alt, className, fallback, eager }: SmartImageProps) {
  const [failed, setFailed] = useState(false);
  const resolved = imageSrc(src, version);
  useEffect(() => {
    setFailed(false);
  }, [resolved]);
  if (!resolved || failed) return <>{fallback}</>;
  return (
    <img
      src={resolved}
      alt={alt}
      className={className}
      loading={eager ? "eager" : "lazy"}
      decoding={eager ? "sync" : "async"}
      draggable={false}
      onError={() => setFailed(true)}
    />
  );
}
