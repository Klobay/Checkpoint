import { useRef } from 'react';
import { useApp } from '../../app/store';
import { Dialog } from '../../components/Dialog';
import { Button } from '../../components/Button';

export function ConfirmDialog() {
  const { confirmState, closeConfirm } = useApp();
  // Its words stay while it fades out.
  const last = useRef(confirmState);
  if (confirmState) last.current = confirmState;
  const c = last.current;
  return (
    <Dialog
      open={!!confirmState}
      onClose={() => closeConfirm(false)}
      title={c?.title ?? ''}
      width={440}
      footer={
        <>
          <Button variant="ghost" onClick={() => closeConfirm(false)} data-autofocus={c?.danger ? true : undefined}>
            Cancel
          </Button>
          <Button variant={c?.danger ? 'danger' : 'primary'} onClick={() => closeConfirm(true)} data-autofocus={c?.danger ? undefined : true}>
            {c?.confirmLabel}
          </Button>
        </>
      }
    >
      <div className="confirm-body">{c?.body}</div>
    </Dialog>
  );
}
