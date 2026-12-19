import { ArrowLeft } from 'lucide-react';
import { useApp } from '../../app/store';

/** Back link for the screens opened from Settings. */
export function BackToSettings() {
  const { navigate } = useApp();
  return (
    <button className="back-link" onClick={() => navigate('settings')}>
      <ArrowLeft size={15} />
      Settings
    </button>
  );
}
