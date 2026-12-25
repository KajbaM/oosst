import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { describe, expect, it } from 'vitest';
import { layerCanvas, useCanvasRevision } from './canvasRestore';

describe('NFR-REL-018 pictures after a loss of the canvas', () => {
  it('nfr_rel_018_a_restored_canvas_draws_each_picture_again', () => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    const Picture = () => <canvas data-revision={useCanvasRevision()} />;
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    act(() =>
      root.render(
        <>
          <Picture />
          <Picture />
        </>,
      ),
    );
    const pictures = [...container.querySelectorAll('canvas')];
    const revisions = () => pictures.map((canvas) => Number(canvas.dataset.revision));
    const [start] = revisions();
    // The event of a canvas in the page does not bubble.
    act(() => void pictures[1].dispatchEvent(new Event('contextrestored')));
    expect(revisions()).toEqual([start + 1, start + 1]);
    // A cached layer is not in the page.
    act(() => void layerCanvas().dispatchEvent(new Event('contextrestored')));
    expect(revisions()).toEqual([start + 2, start + 2]);
    act(() => root.unmount());
    container.remove();
  });
});
