import { Link } from '@inertiajs/react';
import {
    Children,
    createContext,
    Fragment,
    isValidElement,
    useCallback,
    useContext,
    useEffect,
    useId,
    useRef,
    useState,
    type ButtonHTMLAttributes,
    type InputHTMLAttributes,
    type KeyboardEvent as ReactKeyboardEvent,
    type OptionHTMLAttributes,
    type ReactNode,
    type TextareaHTMLAttributes,
} from 'react';
import { api, errorMessage, type Json } from './api';

const control =
    'w-full rounded-lg border border-zinc-300 bg-white px-3 py-2 text-sm text-zinc-900 shadow-xs outline-none transition placeholder:text-zinc-400 hover:border-zinc-400 focus:border-emerald-600 focus:ring-3 focus:ring-emerald-600/15 disabled:bg-zinc-100 disabled:text-zinc-500';

export function Input(props: InputHTMLAttributes<HTMLInputElement>) {
    return <input {...props} className={`${control} ${props.className ?? ''}`} />;
}

export function Textarea(props: TextareaHTMLAttributes<HTMLTextAreaElement>) {
    return <textarea rows={4} {...props} className={`${control} ${props.className ?? ''}`} />;
}

interface SelectOption {
    value: string;
    label: string;
    group?: string;
    disabled?: boolean;
}

function textOf(node: ReactNode): string {
    return Children.toArray(node)
        .map((child) => (typeof child === 'string' || typeof child === 'number' ? String(child) : ''))
        .join('');
}

/** Reads `<option>` and `<optgroup>` children into a flat list of choices. */
function optionsFrom(children: ReactNode, group?: string): SelectOption[] {
    return Children.toArray(children).flatMap((child): SelectOption[] => {
        if (!isValidElement<OptionHTMLAttributes<HTMLOptionElement> & { label?: string }>(child)) {
            return [];
        }

        if (child.type === 'optgroup') {
            return optionsFrom(child.props.children, child.props.label);
        }

        if (child.type === 'option') {
            const label = textOf(child.props.children);

            return [{ value: String(child.props.value ?? label), label, group, disabled: child.props.disabled }];
        }

        return optionsFrom(child.props.children, group);
    });
}

interface SelectProps {
    value?: string | number | null;
    onChange: (value: string) => void;
    /** `<option>` elements, optionally inside `<optgroup>` elements. */
    children: ReactNode;
    className?: string;
    disabled?: boolean;
    placeholder?: string;
    'aria-label'?: string;
}

/** A dropdown with a search box, written like a native `<select>`. */
export function Select({
    value,
    onChange,
    children,
    className,
    disabled,
    placeholder = 'Choose…',
    'aria-label': ariaLabel,
}: SelectProps) {
    const options = optionsFrom(children);
    const selected = options.find((option) => option.value === String(value ?? ''));
    const [open, setOpen] = useState(false);
    const [search, setSearch] = useState('');
    const [active, setActive] = useState(0);
    const [alignEnd, setAlignEnd] = useState(false);
    const root = useRef<HTMLDivElement>(null);
    const list = useRef<HTMLUListElement>(null);
    const searchBox = useRef<HTMLInputElement>(null);
    const id = useId();

    const words = search.toLowerCase().split(/\s+/).filter(Boolean);
    const matches = options.filter((option) => {
        const haystack = `${option.label} ${option.group ?? ''}`.toLowerCase();

        return words.every((word) => haystack.includes(word));
    });

    useEffect(() => {
        if (!open) {
            return;
        }

        const close = (event: MouseEvent) => {
            if (!root.current?.contains(event.target as Node)) {
                setOpen(false);
            }
        };
        document.addEventListener('mousedown', close);

        return () => document.removeEventListener('mousedown', close);
    }, [open]);

    useEffect(() => {
        list.current?.querySelector('[data-active="true"]')?.scrollIntoView({ block: 'nearest' });
    }, [active, open]);

    const show = () => {
        setSearch('');
        setActive(
            Math.max(
                options.findIndex((option) => option === selected),
                0,
            ),
        );
        // The list is at least 12rem wide, so near the right edge it opens leftwards instead of widening the page.
        const box = root.current?.getBoundingClientRect();
        setAlignEnd(!!box && box.left + Math.max(box.width, 192) > document.documentElement.clientWidth - 8);
        setOpen(true);
    };

    useEffect(() => {
        if (open) {
            searchBox.current?.focus({ preventScroll: true });
        }
    }, [open]);

    const choose = (option?: SelectOption) => {
        if (option && !option.disabled) {
            onChange(option.value);
            setOpen(false);
            root.current?.querySelector('button')?.focus();
        }
    };

    const onKeyDown = (event: ReactKeyboardEvent<HTMLInputElement>) => {
        if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            event.preventDefault();
            const step = event.key === 'ArrowDown' ? 1 : -1;
            setActive((current) => Math.min(Math.max(current + step, 0), matches.length - 1));
        } else if (event.key === 'Enter') {
            event.preventDefault();
            choose(matches[active]);
        } else if (event.key === 'Escape') {
            event.stopPropagation();
            setOpen(false);
            root.current?.querySelector('button')?.focus();
        } else if (event.key === 'Tab') {
            setOpen(false);
        }
    };

    return (
        <div ref={root} className={`relative w-full ${className ?? ''}`}>
            <button
                type="button"
                disabled={disabled}
                aria-haspopup="listbox"
                aria-expanded={open}
                aria-label={ariaLabel}
                onClick={() => (open ? setOpen(false) : show())}
                onKeyDown={(event) => {
                    if (event.key === 'ArrowDown' && !open) {
                        event.preventDefault();
                        show();
                    }
                }}
                className={`${control} flex items-center justify-between gap-2 text-left`}
            >
                <span className={`truncate ${selected ? '' : 'text-zinc-500'}`}>{selected?.label ?? placeholder}</span>
                <svg
                    viewBox="0 0 20 20"
                    className="size-4 shrink-0 text-zinc-500"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.8"
                    aria-hidden="true"
                >
                    <path d="m6 8 4 4 4-4" strokeLinecap="round" strokeLinejoin="round" />
                </svg>
            </button>
            {open && (
                <div
                    className={`animate-rise-in absolute z-30 mt-1.5 w-full min-w-48 overflow-hidden ${alignEnd ? 'right-0' : 'left-0'} rounded-xl bg-white shadow-xl ring-1 ring-zinc-950/10`}
                >
                    <div className="border-b border-zinc-100 p-1.5">
                        <input
                            ref={searchBox}
                            role="combobox"
                            aria-expanded="true"
                            aria-controls={id}
                            aria-activedescendant={matches[active] ? `${id}-${active}` : undefined}
                            aria-label="Search options"
                            placeholder="Search…"
                            value={search}
                            onChange={(event) => {
                                setSearch(event.target.value);
                                setActive(0);
                            }}
                            onKeyDown={onKeyDown}
                            className="w-full rounded px-2 py-1.5 text-sm outline-none placeholder:text-zinc-400"
                        />
                    </div>
                    <ul ref={list} id={id} role="listbox" className="max-h-64 overflow-y-auto p-1">
                        {matches.map((option, index) => (
                            <Fragment key={`${option.group ?? ''}:${option.value}`}>
                                {option.group && option.group !== matches[index - 1]?.group && (
                                    <li
                                        role="presentation"
                                        className="px-2 pt-2 pb-1 text-[11px] font-semibold tracking-wide text-zinc-500 uppercase"
                                    >
                                        {option.group}
                                    </li>
                                )}
                                <li
                                    id={`${id}-${index}`}
                                    role="option"
                                    aria-selected={option === selected}
                                    aria-disabled={option.disabled}
                                    data-active={index === active}
                                    onMouseEnter={() => setActive(index)}
                                    onMouseDown={(event) => event.preventDefault()}
                                    onClick={() => choose(option)}
                                    className={`flex cursor-pointer items-center justify-between gap-2 rounded px-2 py-1.5 text-sm ${index === active ? 'bg-emerald-50 text-emerald-900' : 'text-zinc-800'} ${option.disabled ? 'cursor-not-allowed opacity-40' : ''}`}
                                >
                                    <span className="truncate">{option.label}</span>
                                    {option === selected && <span aria-hidden="true">✓</span>}
                                </li>
                            </Fragment>
                        ))}
                        {matches.length === 0 && (
                            <li className="px-2 py-3 text-center text-sm text-zinc-500">No matches.</li>
                        )}
                    </ul>
                </div>
            )}
        </div>
    );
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
        <label className="flex cursor-pointer items-center gap-2 text-sm text-zinc-800">
            <input
                type="checkbox"
                className="size-4 cursor-pointer rounded border-zinc-300 accent-emerald-700"
                checked={checked}
                onChange={(event) => onChange(event.target.checked)}
            />
            {label}
        </label>
    );
}

type Variant = 'primary' | 'secondary' | 'danger' | 'ghost';

const variants: Record<Variant, string> = {
    primary: 'bg-emerald-700 text-white shadow-xs hover:bg-emerald-800 active:bg-emerald-900',
    secondary: 'border border-zinc-300 bg-white text-zinc-800 shadow-xs hover:bg-zinc-50 active:bg-zinc-100',
    danger: 'border border-red-200 bg-white text-red-700 shadow-xs hover:bg-red-50 active:bg-red-100',
    ghost: 'text-zinc-600 hover:bg-zinc-100 hover:text-zinc-900 active:bg-zinc-200',
};

const buttonBase =
    'inline-flex cursor-pointer items-center justify-center gap-1.5 rounded-lg px-3 py-2 text-sm font-medium whitespace-nowrap transition outline-none focus-visible:ring-3 focus-visible:ring-emerald-600/30 disabled:cursor-not-allowed disabled:opacity-50';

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
        <section className={`rounded-xl border border-zinc-200 bg-white shadow-xs ${className ?? ''}`}>
            {(title || actions) && (
                <header className="flex items-center justify-between gap-3 border-b border-zinc-100 px-5 py-3.5">
                    <h2 className="text-sm font-semibold text-zinc-900">{title}</h2>
                    <div className="flex items-center gap-2">{actions}</div>
                </header>
            )}
            <div className="flex flex-col gap-4 p-5">{children}</div>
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
                <h1 className="text-2xl font-semibold tracking-tight text-zinc-900">{title}</h1>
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
            <div className="flex flex-col items-center gap-3 rounded-xl border border-dashed border-zinc-300 bg-white px-6 py-12 text-center">
                <span className="flex size-10 items-center justify-center rounded-full bg-zinc-100 text-zinc-400">
                    <svg
                        viewBox="0 0 24 24"
                        className="size-5"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="1.6"
                        aria-hidden="true"
                    >
                        <path
                            d="M4 13 7 5h10l3 8v6H4zM4 13h5l1 2h4l1-2h5"
                            strokeLinecap="round"
                            strokeLinejoin="round"
                        />
                    </svg>
                </span>
                <p className="text-sm text-zinc-500">{empty}</p>
            </div>
        );
    }

    return (
        <div className="overflow-x-auto rounded-xl border border-zinc-200 bg-white shadow-xs">
            <table className="w-full text-left text-sm">
                <thead className="border-b border-zinc-200 bg-zinc-50/70 text-xs tracking-wide text-zinc-500 uppercase">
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
                        <tr key={row.id ?? row.slug ?? index} className="transition-colors hover:bg-zinc-50">
                            {columns.map((column) => (
                                <td key={column.label} className={`px-4 py-3 align-middle ${column.className ?? ''}`}>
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
    narrow,
}: {
    title: ReactNode;
    onClose: () => void;
    children: ReactNode;
    wide?: boolean;
    narrow?: boolean;
}) {
    useEffect(() => {
        const close = (event: KeyboardEvent) => event.key === 'Escape' && onClose();
        window.addEventListener('keydown', close);

        return () => window.removeEventListener('keydown', close);
    }, [onClose]);

    return (
        <div
            className="animate-fade-in fixed inset-0 z-40 flex items-start justify-center overflow-y-auto bg-zinc-950/50 p-4 backdrop-blur-xs sm:p-10"
            onMouseDown={(event) => event.target === event.currentTarget && onClose()}
        >
            <div
                role="dialog"
                aria-modal="true"
                className={`animate-pop-in w-full rounded-2xl bg-white shadow-2xl ring-1 ring-zinc-950/5 ${wide ? 'max-w-4xl' : narrow ? 'mt-[12vh] max-w-md' : 'max-w-xl'}`}
            >
                <header className="flex items-center justify-between gap-3 border-b border-zinc-100 py-3 pr-3 pl-5">
                    <h2 className="text-base font-semibold text-zinc-900">{title}</h2>
                    <Button variant="ghost" className="px-2" onClick={onClose} aria-label="Close">
                        <CloseIcon />
                    </Button>
                </header>
                <div className="flex flex-col gap-4 p-5">{children}</div>
            </div>
        </div>
    );
}

function CloseIcon() {
    return (
        <svg
            viewBox="0 0 20 20"
            className="size-4"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.8"
            aria-hidden="true"
        >
            <path d="m5 5 10 10M15 5 5 15" strokeLinecap="round" />
        </svg>
    );
}

interface DialogOptions {
    title: string;
    message?: ReactNode;
    confirmLabel?: string;
    /** Colours the confirm button red, for actions that cannot be undone. */
    danger?: boolean;
    /** Text the person must type before they can confirm. */
    typed?: string;
    /** Shows a text box and resolves with what was typed. */
    input?: { label: string; placeholder?: string; initial?: string };
}

interface OpenDialog extends DialogOptions {
    resolve: (answer: string | null) => void;
}

let openDialog: ((dialog: OpenDialog) => void) | null = null;

function show(options: DialogOptions): Promise<string | null> {
    return new Promise((resolve) => {
        if (openDialog) {
            openDialog({ ...options, resolve });
        } else {
            resolve(null);
        }
    });
}

/** Asks the person to confirm an action. Resolves `true` when they do. */
export async function confirmAction(options: Omit<DialogOptions, 'input'>): Promise<boolean> {
    return (await show(options)) !== null;
}

/** Asks the person for a line of text. Resolves `null` when they cancel or leave it empty. */
export async function askFor(
    options: Omit<DialogOptions, 'typed' | 'danger'> & { label: string; placeholder?: string },
) {
    const { label, placeholder, ...rest } = options;

    return (await show({ ...rest, input: { label, placeholder } })) || null;
}

/** Draws the dialogs that `confirmAction` and `askFor` open. Mounted once, by `ToastProvider`. */
function DialogHost() {
    const [dialog, setDialog] = useState<OpenDialog | null>(null);
    const [text, setText] = useState('');

    useEffect(() => {
        openDialog = (next) => {
            setText(next.input?.initial ?? '');
            setDialog(next);
        };

        return () => {
            openDialog = null;
        };
    }, []);

    const close = useCallback(
        (answer: string | null) => {
            dialog?.resolve(answer);
            setDialog(null);
        },
        [dialog],
    );
    const cancel = useCallback(() => close(null), [close]);

    if (!dialog) {
        return null;
    }

    const needsText = Boolean(dialog.typed ?? dialog.input);
    const ready = dialog.typed ? text === dialog.typed : dialog.input ? text.trim() !== '' : true;

    return (
        <Modal title={dialog.title} onClose={cancel} narrow>
            <form
                className="flex flex-col gap-4"
                onSubmit={(event) => {
                    event.preventDefault();
                    if (ready) {
                        close(needsText ? text.trim() : '');
                    }
                }}
            >
                {dialog.message && <div className="text-sm leading-relaxed text-zinc-600">{dialog.message}</div>}
                {dialog.typed && (
                    <Labeled
                        label={
                            <>
                                Type{' '}
                                <code className="rounded bg-zinc-100 px-1.5 py-0.5 text-[13px]">{dialog.typed}</code> to
                                confirm
                            </>
                        }
                    >
                        <Input
                            autoFocus
                            autoComplete="off"
                            value={text}
                            onChange={(event) => setText(event.target.value)}
                        />
                    </Labeled>
                )}
                {dialog.input && (
                    <Labeled label={dialog.input.label}>
                        <Input
                            autoFocus
                            placeholder={dialog.input.placeholder}
                            value={text}
                            onChange={(event) => setText(event.target.value)}
                        />
                    </Labeled>
                )}
                <div className="flex justify-end gap-2">
                    <Button onClick={cancel}>Cancel</Button>
                    <Button
                        type="submit"
                        autoFocus={!needsText}
                        disabled={!ready}
                        variant="primary"
                        className={dialog.danger ? 'bg-red-600 hover:bg-red-700 active:bg-red-800' : ''}
                    >
                        {dialog.confirmLabel ?? 'Confirm'}
                    </Button>
                </div>
            </form>
        </Modal>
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
            <DialogHost />
            <div
                className="fixed right-4 bottom-4 z-50 flex w-80 max-w-[calc(100vw-2rem)] flex-col gap-2"
                aria-live="polite"
            >
                {toasts.map((toast) => (
                    <div
                        key={toast.id}
                        className="animate-slide-in flex items-start gap-3 rounded-xl bg-white p-3.5 text-sm text-zinc-800 shadow-lg ring-1 ring-zinc-950/10"
                    >
                        <span
                            className={`mt-0.5 flex size-5 shrink-0 items-center justify-center rounded-full text-white ${toast.failed ? 'bg-red-600' : 'bg-emerald-600'}`}
                        >
                            <svg
                                viewBox="0 0 20 20"
                                className="size-3"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="2.6"
                                aria-hidden="true"
                            >
                                <path
                                    d={toast.failed ? 'M10 5v6M10 14.5v.5' : 'm5 10.5 3.5 3.5L15 7'}
                                    strokeLinecap="round"
                                    strokeLinejoin="round"
                                />
                            </svg>
                        </span>
                        <p className="min-w-0 flex-1 whitespace-pre-line">{toast.text}</p>
                        <button
                            type="button"
                            aria-label="Dismiss"
                            className="rounded p-0.5 text-zinc-400 hover:text-zinc-700"
                            onClick={() => setToasts((current) => current.filter((item) => item.id !== toast.id))}
                        >
                            <CloseIcon />
                        </button>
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
    if (error) {
        return (
            <div className="mx-auto mt-10 max-w-md rounded-xl border border-red-200 bg-red-50 p-5 text-center text-sm text-red-800">
                {error}
            </div>
        );
    }

    return (
        <div className="flex flex-col gap-4" role="status" aria-label="Loading">
            <div className="skeleton h-8 w-48 rounded-lg" />
            <div className="skeleton h-10 w-full max-w-xs rounded-lg" />
            <div className="rounded-xl border border-zinc-200 bg-white p-5">
                <div className="flex flex-col gap-3">
                    {[100, 92, 96, 80].map((width, index) => (
                        <div key={index} className="skeleton h-4 rounded" style={{ width: `${width}%` }} />
                    ))}
                </div>
            </div>
        </div>
    );
}

export function formatDate(value?: string | null): string {
    return value ? new Date(value).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' }) : '';
}
