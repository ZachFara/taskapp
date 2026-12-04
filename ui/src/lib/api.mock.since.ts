// Port of crates/core/src/since.rs over steps the seed gives: the mock records no steps by others itself.
import type { Issue, SinceReport, SinceStep } from './bindings';

export function sinceApi(issues: () => Issue[], steps: SinceStep[], fail: (kind: string, message: string) => never) {
  let seen: string | null = null;
  const from = () => seen ?? new Date(Date.now() - 86_400_000).toISOString();
  return {
    report: (): SinceReport => {
      const since = from();
      const live = steps.filter((s) => s.at > since).sort((a, b) => (a.at < b.at ? 1 : -1));
      const ids = new Set(live.flatMap((s) => [...s.created, ...s.changed, ...s.commented]));
      return { since, until: new Date().toISOString(), steps: structuredClone(live), issues: structuredClone(issues().filter((i) => ids.has(i.id))), filed_by_you: 0 };
    },
    markSeen: (at: string) => {
      const now = new Date().toISOString();
      seen = at < now ? at : now;
      return null;
    },
    /** Takes the step out; the issues it filed go to the Archive, as undoing a create does. */
    revert: (step: number) => {
      const at = steps.findIndex((s) => s.step === step);
      if (at < 0) fail('Invalid', `step ${step} is not there or already undone`);
      const [gone] = steps.splice(at, 1);
      for (const i of issues()) if (gone.created.includes(i.id)) i.archived_at = new Date().toISOString();
    },
  };
}

/** Demo work by AI over the last hours, for mock mode. */
export function demoSince(): SinceStep[] {
  const ago = (h: number) => new Date(Date.now() - h * 3_600_000).toISOString();
  const step = (step: number, label: string, source: SinceStep['source'], h: number, s: Partial<SinceStep>): SinceStep => ({ step, label, source, agent: null, at: ago(h), created: [], changed: [], commented: [], ...s });
  return [
    step(901, 'Filed 6 issues from a plan', 'Cli', 2.5, { agent: 'Curia', created: [17, 18, 19, 20, 21, 22], commented: [17, 18] }),
    step(902, 'Created ABC-23', 'Agent', 1.6, { created: [23] }),
    step(903, 'Updated issue', 'Cli', 1.2, { changed: [5] }),
    step(904, 'Added comment', 'Agent', 0.5, { commented: [6] }),
  ];
}
