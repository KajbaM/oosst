import { Trash2 } from 'lucide-react';

interface Props {
  /** The question, for example "Delete Ana? You cannot undo this." */
  question: string;
  cancelText: string;
  confirmText: string;
  busy: boolean;
  onCancel: () => void;
  onConfirm: () => void;
}

/** The confirmation of a delete. It replaces the buttons of the row. */
export default function DeleteConfirm({
  question,
  cancelText,
  confirmText,
  busy,
  onCancel,
  onConfirm,
}: Props) {
  return (
    <div className="shooter-actions shooter-confirm">
      <span>{question}</span>
      <button type="button" className="button button-secondary" autoFocus onClick={onCancel}>
        {cancelText}
      </button>
      <button type="button" className="button button-danger" disabled={busy} onClick={onConfirm}>
        <Trash2 size={14} /> {confirmText}
      </button>
    </div>
  );
}
