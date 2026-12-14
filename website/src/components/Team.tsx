import type { OperatorProfile } from "@/lib/githubOperators";

export function Team({ operators }: { readonly operators: readonly OperatorProfile[] }) {
  return (
    <ul className="team">
      {operators.map((op) => (
        <li key={op.username} className="panel">
          {op.artUrl ? (
            // eslint-disable-next-line @next/next/no-img-element
            <img className="team-art" src={op.artUrl} alt="" width={400} height={400} loading="lazy" decoding="async" />
          ) : null}
          <p className="mono muted">
            {op.code} · {op.role}
          </p>
          <h3>{op.displayName}</h3>
          <p className="body">{op.bio}</p>
          <a className="mono team-link" href={op.profileUrl} rel="noopener">
            @{op.username}
            {op.commitCount !== null ? ` · ${op.commitCount} commit` : ""} ↗
          </a>
        </li>
      ))}
    </ul>
  );
}
