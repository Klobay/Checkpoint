import type { ScreenTransition } from './expand';

// Motion presets from DESIGN.md: 120–220ms, ease-out, restrained distances.
export const ease = [0.2, 0.8, 0.2, 1] as const;
export const dur = { fast: 0.12, med: 0.16, slow: 0.22 } as const;

export const fadeSlide = (y = 6) => ({
  initial: { opacity: 0, y },
  animate: { opacity: 1, y: 0, transition: { duration: dur.slow, ease } },
  exit: { opacity: 0, y: -y / 2, transition: { duration: dur.fast, ease } },
});

/**
 * A game's page growing out of its card (and back): longer than other motion
 * because it covers the whole screen, with an emphasized ease.
 */
export const EXPAND = { duration: 0.42, ease: [0.3, 0, 0, 1] as const };
const OPEN = 'inset(0px 0px 0px 0px round 0px)';

/** Screen changes, chosen by `screenTransition` and passed as `custom`. */
export const screenVariants = {
  enter: (t: ScreenTransition) =>
    t.kind === 'expand'
      ? { opacity: 1, clipPath: t.clip ?? OPEN }
      : t.kind === 'collapse'
        ? { opacity: 1 }
        : t.kind === 'slide'
          ? { opacity: 0, y: 16 * t.dir }
          : { opacity: 0 },
  center: (t: ScreenTransition) =>
    t.kind === 'expand'
      ? { opacity: 1, clipPath: OPEN, transition: EXPAND, transitionEnd: { clipPath: 'none' } }
      : { opacity: 1, y: 0, transition: { duration: dur.slow, ease } },
  exit: (t: ScreenTransition) =>
    t.kind === 'collapse'
      ? { clipPath: [OPEN, t.clip ?? OPEN], transition: EXPAND }
      : t.kind === 'expand'
        ? { opacity: 0, transition: { duration: EXPAND.duration, ease } }
        : t.kind === 'slide'
          ? { opacity: 0, y: -10 * t.dir, transition: { duration: dur.fast, ease } }
          : { opacity: 0, transition: { duration: dur.fast, ease } },
};

export const dialogMotion = {
  initial: { opacity: 0, scale: 0.98, y: 4 },
  animate: { opacity: 1, scale: 1, y: 0, transition: { duration: dur.slow, ease } },
  exit: { opacity: 0, scale: 0.985, transition: { duration: dur.fast, ease } },
};

/** Stagger list items 20ms apart, capped at 8 so long lists don't drag. */
export const stagger = (i: number) => ({
  initial: { opacity: 0, y: 4 },
  animate: { opacity: 1, y: 0, transition: { duration: dur.med, ease, delay: Math.min(i, 8) * 0.02 } },
});
