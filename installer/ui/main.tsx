import { createRoot } from 'react-dom/client';
import { MotionConfig } from 'motion/react';
import '@fontsource-variable/figtree';
import '@fontsource/press-start-2p/400.css';
import '../../src/styles/tokens.css';
import '../../src/styles/base.css';
import '../../src/styles/components.css';
import './setup.css';
import { Setup } from './Setup';

createRoot(document.getElementById('root')!).render(
  <MotionConfig reducedMotion="user">
    <Setup />
  </MotionConfig>,
);
