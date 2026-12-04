export type Commit = {
  hash: string;
  author: string;
  author_email?: string;
  date: string;
  subject: string;
  parents: string[];
  refs: string;
  local_only: boolean;
  origin_only?: boolean;
  incoming: boolean;
  incoming_for_pull: boolean;
  incoming_branches: string[];
};

export function contributorIdentity({ author, author_email }: Commit) {
  return author_email?.trim().toLowerCase() || author.trim();
}

export function historyContributors(commits: readonly Commit[]) {
  const latest = new Map<string, Commit>();
  for (const commit of commits) {
    const identity = contributorIdentity(commit);
    if (!identity) continue;
    const previous = latest.get(identity);
    if (!previous || Date.parse(commit.date) > Date.parse(previous.date)) {
      latest.set(identity, commit);
    }
  }
  return Array.from(latest, ([identity, commit]) => ({ identity, commit }))
    .sort((a, b) => Date.parse(b.commit.date) - Date.parse(a.commit.date));
}

type Lane = { hash: string; sourceHash?: string; color: number; dashed?: boolean; incoming?: boolean; incomingForPull?: boolean; incomingBranches?: string[] };
type Edge = {
  from: number;
  to: number;
  color: number;
  part: "top" | "bottom";
  merge?: boolean;
  sourceHash?: string;
  dashed?: boolean;
  incoming?: boolean;
  incomingForPull?: boolean;
  incomingBranches?: string[];
};

export function layoutHistory(commits: Commit[]) {
  const remaining = new Set(commits.map(({ hash }) => hash));
  let lanes: Lane[] = [];
  let nextColor = 0;
  let width = 1;
  const rows = commits.map((commit) => {
    remaining.delete(commit.hash);
    let index = lanes.findIndex(({ hash }) => hash === commit.hash);
    const entering = index !== -1;
    if (!entering) {
      index = lanes.length;
      lanes.push({ hash: commit.hash, color: nextColor++ });
    }
    const current = lanes[index];
    const next = lanes.filter(({ hash }) => hash !== commit.hash);
    const edges: Edge[] = [];
    for (const [from, lane] of lanes.entries()) {
      if (from !== index || entering) {
        edges.push({ from, to: from, color: lane.color, dashed: lane.dashed, sourceHash: lane.sourceHash, incoming: lane.incoming, incomingForPull: lane.incomingForPull, incomingBranches: lane.incomingBranches, part: "top" });
      }
    }
    const isMerge = commit.parents.length > 1;
    const dashed = commit.local_only || commit.incoming || !!commit.origin_only;
    const parents = commit.parents.filter((hash) => remaining.has(hash));
    parents.forEach((hash, parentIndex) => {
      if (next.some((lane) => lane.hash === hash)) return;
      const lane = {
        hash,
        sourceHash: commit.hash,
        dashed,
        incoming: commit.incoming,
        incomingForPull: commit.incoming_for_pull,
        incomingBranches: commit.incoming_branches,
        color: parentIndex === 0 ? current.color : nextColor++,
      };
      if (parentIndex === 0) next.splice(index, 0, lane);
      else next.push(lane);
    });
    for (const [from, lane] of lanes.entries()) {
      if (from === index) continue;
      const to = next.indexOf(lane);
      edges.push({ from, to, color: lane.color, dashed: lane.dashed, sourceHash: lane.sourceHash, incoming: lane.incoming, incomingForPull: lane.incomingForPull, incomingBranches: lane.incomingBranches, part: "bottom" });
    }
    for (const hash of parents) {
      const to = next.findIndex((lane) => lane.hash === hash);
      edges.push({
        from: index,
        to,
        color: next[to].color,
        part: "bottom",
        merge: isMerge,
        sourceHash: commit.hash,
        dashed,
        incoming: commit.incoming,
        incomingForPull: commit.incoming_for_pull,
        incomingBranches: commit.incoming_branches,
      });
    }
    width = Math.max(width, lanes.length, next.length);
    lanes = next;
    return { index, color: current.color, edges, isMerge };
  });
  return { width, rows };
}
