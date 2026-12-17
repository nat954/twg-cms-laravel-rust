import { Link } from '@inertiajs/react';
import {
    createContext,
    useCallback,
    useContext,
    useEffect,
    useState,
    type ButtonHTMLAttributes,
    type InputHTMLAttributes,
    type ReactNode,
    type SelectHTMLAttributes,
    type TextareaHTMLAttributes,
} from 'react';
import { api, errorMessage, type Json } from './api';

const control =
    'w-full rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm text-zinc-900 shadow-xs outline-none focus:border-emerald-600 focus:ring-2 focus:ring-emerald-600/20 disabled:bg-zinc-100';

export function Input(props: InputHTMLAttributes<HTMLInputElement>) {
    return <input {...props} className={`${control} ${props.className ?? ''}`} />;
}

export function Textarea(props: TextareaHTMLAttributes<HTMLTextAreaElement>) {
    return <textarea rows={4} {...props} className={`${control} ${props.className ?? ''}`} />;
}

export function Select(props: SelectHTMLAttributes<HTMLSelectElement>) {
    return <select {...props} className={`${control} ${props.className ?? ''}`} />;
}

export function Checkbox({
    label,
    checked,
    onChange,
}: {
    label: ReactNode;
    checked: boolean;
    onChange: (checked: boolean) => void;
}) {
    return (
        <label className="flex items-center gap-2 text-sm text-zinc-800">
            <input
                type="checkbox"
                className="size-4 rounded border-zinc-300 accent-emerald-700"
                checked={checked}
                onChange={(event) => onChange(event.target.checked)}
            />
            {label}
        </label>
    );
}

type Variant = 'primary' | 'secondary' | 'danger' | 'ghost';

const variants: Record<Variant, string> = {
    primary: 'bg-emerald-700 text-white hover:bg-emerald-800',
    secondary: 'border border-zinc-300 bg-white text-zinc-800 hover:bg-zinc-50',
    danger: 'border border-red-200 bg-white text-red-700 hover:bg-red-50',
    ghost: 'text-zinc-600 hover:bg-zinc-100',
};

const buttonBase =
    'inline-flex items-center justify-center gap-1.5 rounded-md px-3 py-2 text-sm font-medium transition disabled:opacity-50';

export function Button({
    variant = 'secondary',
    ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: Variant }) {
    return (
        <button type="button" {...props} className={`${buttonBase} ${variants[variant]} ${props.className ?? ''}`} />
    );
}

export function LinkButton({
    href,
    variant = 'secondary',
    children,
}: {
    href: string;
    variant?: Variant;
    children: ReactNode;
}) {
    return (
        <Link href={href} className={`${buttonBase} ${variants[variant]}`}>
            {children}
        </Link>
    );
}

export function Labeled({
    label,
    hint,
    required,
    children,
}: {
    label: ReactNode;
    hint?: ReactNode;
    required?: boolean;
    children: ReactNode;
}) {
    return (
        <div className="flex flex-col gap-1.5">
            <span className="text-sm font-medium text-zinc-800">
                {label}
                {required && <span className="text-red-600"> *</span>}
            </span>
            {children}
            {hint && <span className="text-xs text-zinc-500">{hint}</span>}
        </div>
    );
}

export function Card({
    title,
    actions,
    children,
    className,
}: {
    title?: ReactNode;
    actions?: ReactNode;
    children: ReactNode;
    className?: string;
}) {
    return (
        <section className={`rounded-lg border border-zinc-200 bg-white ${className ?? ''}`}>
            {(title || actions) && (
                <header className="flex items-center justify-between gap-3 border-b border-zinc-200 px-4 py-3">
                    <h2 className="text-sm font-semibold text-zinc-900">{title}</h2>
                    <div className="flex items-center gap-2">{actions}</div>
                </header>
            )}
            <div className="flex flex-col gap-4 p-4">{children}</div>
        </section>
    );
}

export function PageHeader({
    title,
    description,
    actions,
}: {
    title: ReactNode;
    description?: ReactNode;
    actions?: ReactNode;
}) {
    return (
        <div className="flex flex-wrap items-start justify-between gap-3">
            <div>
                <h1 className="text-xl font-semibold text-zinc-900">{title}</h1>
                {description && <p className="mt-1 text-sm text-zinc-500">{description}</p>}
            </div>
            <div className="flex items-center gap-2">{actions}</div>
        </div>
    );
}

export function Badge({ tone = 'zinc', children }: { tone?: 'zinc' | 'green' | 'amber' | 'red'; children: ReactNode }) {
    const tones = {
        zinc: 'bg-zinc-100 text-zinc-700',
        green: 'bg-emerald-100 text-emerald-800',
        amber: 'bg-amber-100 text-amber-800',
        red: 'bg-red-100 text-red-700',
    };

    return (
        <span className={`inline-flex rounded-full px-2 py-0.5 text-xs font-medium ${tones[tone]}`}>{children}</span>
    );
}

export interface Column {
    label: string;
    render: (row: Json) => ReactNode;
    className?: string;
}

export function Table({
    columns,
    rows,
    empty = 'Nothing here yet.',
}: {
    columns: Column[];
    rows: Json[];
    empty?: string;
}) {
    if (rows.length === 0) {
        return (
            <p className="rounded-lg border border-dashed border-zinc-300 bg-white p-8 text-center text-sm text-zinc-500">
                {empty}
            </p>
        );
    }

    return (
        <div className="overflow-x-auto rounded-lg border border-zinc-200 bg-white">
            <table className="w-full text-left text-sm">
                <thead className="border-b border-zinc-200 bg-zinc-50 text-xs tracking-wide text-zinc-500 uppercase">
                    <tr>
                        {columns.map((column) => (
                            <th key={column.label} className={`px-4 py-2.5 font-medium ${column.className ?? ''}`}>
                                {column.label}
                            </th>
                        ))}
                    </tr>
                </thead>
                <tbody className="divide-y divide-zinc-100">
                    {rows.map((row, index) => (
                        <tr key={row.id ?? row.slug ?? index} className="hover:bg-zinc-50">
                            {columns.map((column) => (
                                <td key={column.label} className={`px-4 py-2.5 align-middle ${column.className ?? ''}`}>
                                    {column.render(row)}
                                </td>
                            ))}
                        </tr>
                    ))}
                </tbody>
            </table>
        </div>
    );
}

export function Pager({
    meta,
    onPage,
}: {
    meta?: { page: number; last_page: number; total: number };
    onPage: (page: number) => void;
}) {
    if (!meta || meta.last_page <= 1) {
        return null;
    }

    return (
        <div className="flex items-center justify-between text-sm text-zinc-600">
            <span>
                Page {meta.page} of {meta.last_page} ({meta.total} total)
            </span>
            <div className="flex gap-2">
                <Button disabled={meta.page <= 1} onClick={() => onPage(meta.page - 1)}>
                    Previous
                </Button>
                <Button disabled={meta.page >= meta.last_page} onClick={() => onPage(meta.page + 1)}>
                    Next
                </Button>
            </div>
        </div>
    );
}

export function Modal({
    title,
    onClose,
    children,
    wide,
}: {
    title: ReactNode;
    onClose: () => void;
    children: ReactNode;
    wide?: boolean;
}) {
    useEffect(() => {
        const close = (event: KeyboardEvent) => event.key === 'Escape' && onClose();
        window.addEventListener('keydown', close);

        return () => window.removeEventListener('keydown', close);
    }, [onClose]);

    return (
        <div className="fixed inset-0 z-40 flex items-start justify-center overflow-y-auto bg-zinc-900/40 p-4 sm:p-10">
            <div
                role="dialog"
                aria-modal="true"
                className={`w-full rounded-lg bg-white shadow-xl ${wide ? 'max-w-4xl' : 'max-w-xl'}`}
            >
                <header className="flex items-center justify-between border-b border-zinc-200 px-4 py-3">
                    <h2 className="text-sm font-semibold text-zinc-900">{title}</h2>
                    <Button variant="ghost" onClick={onClose} aria-label="Close">
                        ✕
                    </Button>
                </header>
                <div className="flex flex-col gap-4 p-4">{children}</div>
            </div>
        </div>
    );
}

interface Toast {
    id: number;
    text: string;
    failed: boolean;
}

const ToastContext = createContext<(text: string, failed?: boolean) => void>(() => {});

export function ToastProvider({ children }: { children: ReactNode }) {
    const [toasts, setToasts] = useState<Toast[]>([]);

    const push = useCallback((text: string, failed = false) => {
        const id = Date.now() + Math.random();
        setToasts((current) => [...current, { id, text, failed }]);
        window.setTimeout(
            () => setToasts((current) => current.filter((toast) => toast.id !== id)),
            failed ? 8000 : 3000,
        );
    }, []);

    return (
        <ToastContext.Provider value={push}>
            {children}
            <div className="fixed right-4 bottom-4 z-50 flex max-w-sm flex-col gap-2" aria-live="polite">
                {toasts.map((toast) => (
                    <div
                        key={toast.id}
                        className={`rounded-md px-4 py-3 text-sm whitespace-pre-line text-white shadow-lg ${toast.failed ? 'bg-red-700' : 'bg-zinc-900'}`}
                    >
                        {toast.text}
                    </div>
                ))}
            </div>
        </ToastContext.Provider>
    );
}

/** Returns `run`, which awaits a task and reports its outcome as a toast. */
export function useAction() {
    const toast = useContext(ToastContext);
    const [busy, setBusy] = useState(false);

    const run = useCallback(
        async (task: () => Promise<unknown>, done?: string): Promise<boolean> => {
            setBusy(true);

            try {
                await task();
                if (done) {
                    toast(done);
                }

                return true;
            } catch (error) {
                toast(errorMessage(error), true);

                return false;
            } finally {
                setBusy(false);
            }
        },
        [toast],
    );

    return { run, busy, toast };
}

/** Loads a management API path, and again whenever the path changes or `reload` is called. */
export function useLoad(path: string | null) {
    const [data, setData] = useState<Json>(null);
    const [error, setError] = useState<string | null>(null);
    const [version, setVersion] = useState(0);

    useEffect(() => {
        if (path === null) {
            return;
        }

        let current = true;

        api('GET', path).then(
            (loaded) => {
                if (current) {
                    setData(loaded);
                    setError(null);
                }
            },
            (failure: unknown) => current && setError(errorMessage(failure)),
        );

        return () => {
            current = false;
        };
    }, [path, version]);

    const reload = useCallback(() => setVersion((value) => value + 1), []);

    return { data, error, reload };
}

export function Loading({ error }: { error?: string | null }) {
    return (
        <p className={`p-8 text-center text-sm ${error ? 'text-red-700' : 'text-zinc-500'}`}>{error ?? 'Loading…'}</p>
    );
}

export function formatDate(value?: string | null): string {
    return value ? new Date(value).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' }) : '';
}
