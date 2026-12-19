import { createRoot } from 'react-dom/client';
import { MotionConfig } from 'motion/react';
import '@fontsource/inter/400.css';
import '@fontsource/inter/500.css';
import '@fontsource/inter/600.css';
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
