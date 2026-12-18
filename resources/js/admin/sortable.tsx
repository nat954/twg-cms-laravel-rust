import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react';

const ROW = 'data-sortable-row';
const EDGE = 72;
const SCROLL_STEP = 14;

/** Where the row at `index` ends up once another row has moved from `from` to `to`. */
export function follow(index: number, from: number, to: number): number {
    if (index === from) {
        return to;
    }

    if (from < index && index <= to) {
        return index - 1;
    }

    if (to <= index && index < from) {
        return index + 1;
    }

    return index;
}

/**
 * Reorders a list by dragging a row's handle. Rows swap as the pointer passes
 * their midpoint, so `onMove` is called once per step with adjacent indexes.
 * Spread `row(index)` on each row, which must be a direct child of the list's
 * container, and `grip(index)` on its `DragHandle`.
 */
export function useSortable(onMove: (from: number, to: number) => void) {
    const [dragging, setDragging] = useState<number | null>(null);
    const move = useRef(onMove);
    const stop = useRef<(() => void) | null>(null);
    // A step waits for the render that follows the previous one, because both
    // the rows' positions and the caller's list are stale until then.
    const settled = useRef(true);

    useEffect(() => {
        move.current = onMove;
        settled.current = true;
    });

    useEffect(() => () => stop.current?.(), []);

    const start = (event: ReactPointerEvent<HTMLElement>, index: number) => {
        const container = event.currentTarget.closest(`[${ROW}]`)?.parentElement;

        if (event.button !== 0 || !container) {
            return;
        }

        event.preventDefault();

        let at = index;
        let pointer = event.clientY;
        let frame = 0;

        const rows = () => Array.from(container.children).filter((child) => child.hasAttribute(ROW));

        const step = () => {
            if (!settled.current) {
                return;
            }

            const list = rows();
            const middle = (row?: Element) => {
                const box = row?.getBoundingClientRect();

                return box ? box.top + box.height / 2 : null;
            };
            const below = middle(list[at + 1]);
            const above = middle(list[at - 1]);
            const to = below !== null && pointer > below ? at + 1 : above !== null && pointer < above ? at - 1 : at;

            if (to !== at) {
                settled.current = false;
                move.current(at, to);
                at = to;
                setDragging(to);
            }
        };

        const tick = () => {
            const speed = pointer < EDGE ? -SCROLL_STEP : pointer > window.innerHeight - EDGE ? SCROLL_STEP : 0;

            if (speed) {
                window.scrollBy(0, speed);
                step();
            }

            frame = window.requestAnimationFrame(tick);
        };

        const track = (moving: PointerEvent) => {
            pointer = moving.clientY;
            step();
        };

        const finish = () => {
            window.cancelAnimationFrame(frame);
            window.removeEventListener('pointermove', track);
            window.removeEventListener('pointerup', finish);
            window.removeEventListener('pointercancel', finish);
            document.body.classList.remove('sorting');
            stop.current = null;
            setDragging(null);
        };

        stop.current = finish;
        window.addEventListener('pointermove', track);
        window.addEventListener('pointerup', finish);
        window.addEventListener('pointercancel', finish);
        document.body.classList.add('sorting');
        frame = window.requestAnimationFrame(tick);
        setDragging(index);
    };

    return {
        dragging,
        row: (index: number) => ({ [ROW]: true, 'data-dragging': dragging === index ? true : undefined }),
        grip: (index: number) => ({
            onPointerDown: (event: ReactPointerEvent<HTMLElement>) => start(event, index),
        }),
    };
}

export function DragHandle(props: { onPointerDown: (event: ReactPointerEvent<HTMLElement>) => void }) {
    return (
        <span
            {...props}
            title="Drag to reorder"
            aria-hidden="true"
            className="inline-flex shrink-0 cursor-grab touch-none items-center justify-center rounded-lg px-2 py-2 text-zinc-400 transition select-none hover:bg-zinc-100 hover:text-zinc-700"
        >
            <svg width="10" height="16" viewBox="0 0 10 16" fill="currentColor">
                <circle cx="2" cy="3" r="1.5" />
                <circle cx="8" cy="3" r="1.5" />
                <circle cx="2" cy="8" r="1.5" />
                <circle cx="8" cy="8" r="1.5" />
                <circle cx="2" cy="13" r="1.5" />
                <circle cx="8" cy="13" r="1.5" />
            </svg>
        </span>
    );
}
