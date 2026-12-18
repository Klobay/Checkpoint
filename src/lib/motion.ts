// Motion presets from DESIGN.md: 120–220ms, ease-out, restrained distances.
export const ease = [0.2, 0.8, 0.2, 1] as const;
export const dur = { fast: 0.12, med: 0.16, slow: 0.22 } as const;

export const fadeSlide = (y = 6) => ({
  initial: { opacity: 0, y },
  animate: { opacity: 1, y: 0, transition: { duration: dur.slow, ease } },
  exit: { opacity: 0, y: -y / 2, transition: { duration: dur.fast, ease } },
});

/**
 * Screens that share a flying element (a game's cover): the new screen isn't
 * faded as a whole, or the cover would fade too; its other parts fade in themselves.
 */
export const sharedScreen = {
  initial: { opacity: 1 },
  animate: { opacity: 1 },
  exit: { opacity: 0, transition: { duration: dur.slow, ease } },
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
