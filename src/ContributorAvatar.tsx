import type { CSSProperties } from "react";

export function authorInitials(name: string) {
  return name.trim().split(/\s+/).slice(0, 2)
    .map((word) => Array.from(word)[0] ?? "").join("").toLocaleUpperCase();
}

export function ContributorAvatar({ name, identity }: { name: string; identity: string }) {
  let hash = 0;
  for (const character of identity) {
    hash = (Math.imul(hash, 31) + character.codePointAt(0)!) >>> 0;
  }
  return (
    <span className="contributor-avatar" aria-hidden="true"
      style={{ "--contributor-hue": hash % 360 } as CSSProperties}>
      {authorInitials(name) || "?"}
    </span>
  );
}
