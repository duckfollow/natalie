import { UsersRound } from "lucide-react";
import { useId, useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import { ContributorAvatar } from "./ContributorAvatar";
import type { historyContributors } from "./history-graph";

const visibleCount = 3;

export function ContributorStrip({ contributors, onCommit }: {
  contributors: ReturnType<typeof historyContributors>;
  onCommit: (hash: string) => void;
}) {
  const [expanded, setExpanded] = useState(false);
  const viewportId = useId();
  const viewport = useRef<HTMLDivElement>(null);
  const hasMore = contributors.length > visibleCount;
  const shownCount = expanded ? contributors.length : Math.min(visibleCount, contributors.length);
  useLayoutEffect(() => {
    const element = viewport.current;
    if (!element) return;
    if (!expanded) element.scrollLeft = 0;

    const updateEdges = () => {
      const remaining = element.scrollWidth - element.clientWidth - element.scrollLeft;
      element.toggleAttribute("data-fade-start", expanded && element.scrollLeft > 1);
      element.toggleAttribute("data-fade-end", expanded && remaining > 1);
    };

    updateEdges();
    if (!expanded) return;
    const resize = new ResizeObserver(updateEdges);
    resize.observe(element);
    element.addEventListener("scroll", updateEdges, { passive: true });
    return () => {
      resize.disconnect();
      element.removeEventListener("scroll", updateEdges);
    };
  }, [expanded, contributors.length]);
  if (!contributors.length) return null;

  function renderContributor({ identity, commit }: (typeof contributors)[number], index: number) {
    const title = `${commit.author || "Unknown author"} · ${commit.hash.slice(0, 7)} · ${commit.subject || "Untitled commit"}`;
    return (
      <button type="button" key={identity} title={title} aria-label={`Show commit by ${title}`}
        className="repo-contributor" inert={!expanded && index >= visibleCount} onClick={() => onCommit(commit.hash)}>
        <ContributorAvatar name={commit.author} identity={identity} />
      </button>
    );
  }

  const label = <><UsersRound size={13} aria-hidden="true" /> Contributors</>;

  return (
    <div className="repo-contributors" role="group" aria-label="Contributors">
      <div className="repo-contributors-stack"
        onMouseEnter={() => setExpanded(true)}
        onMouseLeave={() => setExpanded(false)}
        onBlur={(event) => {
          if (!event.currentTarget.contains(event.relatedTarget)) setExpanded(false);
        }}>
        {hasMore ? (
          <button type="button" className="repo-contributors-label repo-contributors-toggle"
            aria-expanded={expanded} aria-controls={viewportId}
            onClick={() => setExpanded((current) => !current)}>
            {label}
          </button>
        ) : <span className="repo-contributors-label">{label}</span>}
        <div ref={viewport} id={viewportId} className="repo-contributor-viewport"
          data-expanded={expanded}
          style={{ "--shown-contributor-count": shownCount } as CSSProperties}>
          <div>{contributors.map(renderContributor)}</div>
        </div>
      </div>
    </div>
  );
}
