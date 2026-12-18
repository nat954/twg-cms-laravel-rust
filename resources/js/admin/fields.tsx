import { useEffect, useRef, useState, type ReactNode } from 'react';
import { api, query, type Json } from './api';
import { askFor, Button, Checkbox, Input, Labeled, Modal, Select, Textarea, useAction } from './ui';

export interface FieldDefinition {
    key: string;
    name: string;
    label: string;
    type: string;
    instructions?: string;
    required?: boolean;
    default_value?: Json;
    choices?: { value: string; label: string }[];
    multiple?: boolean;
    min?: number;
    max?: number;
    post_type?: string[];
    sub_fields?: FieldDefinition[];
    layouts?: Layout[];
    button_label?: string;
    message?: string;
}

export interface Layout {
    key: string;
    name: string;
    label: string;
    sub_fields: FieldDefinition[];
    /** A media id. The key matches ACF Extended, so its exports keep their thumbnails. */
    acfe_flexible_thumbnail?: Json;
    acfe_flexible_category?: string[];
}

type Values = Record<string, Json>;

/** Renders the inputs for a list of field definitions over one object of values. */
export function FieldSet({
    fields,
    values,
    onChange,
}: {
    fields: FieldDefinition[];
    values: Values;
    onChange: (values: Values) => void;
}) {
    const current = values ?? {};

    return (
        <div className="flex flex-col gap-4">
            {fields.map((field) => (
                <FieldRow
                    key={field.key || field.name}
                    field={field}
                    value={current[field.name]}
                    onChange={(value) => onChange({ ...current, [field.name]: value })}
                />
            ))}
        </div>
    );
}

function FieldRow({
    field,
    value,
    onChange,
}: {
    field: FieldDefinition;
    value: Json;
    onChange: (value: Json) => void;
}) {
    if (field.type === 'message') {
        return <p className="rounded-md bg-zinc-50 p-3 text-sm text-zinc-600">{field.message ?? field.label}</p>;
    }

    if (field.type === 'tab' || field.type === 'accordion') {
        return (
            <h3 className="border-b border-zinc-200 pb-1 text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                {field.label}
            </h3>
        );
    }

    return (
        <Labeled label={field.label || field.name} hint={field.instructions} required={field.required}>
            <FieldInput field={field} value={value ?? field.default_value ?? null} onChange={onChange} />
        </Labeled>
    );
}

function FieldInput({
    field,
    value,
    onChange,
}: {
    field: FieldDefinition;
    value: Json;
    onChange: (value: Json) => void;
}) {
    const text = (type: string) => (
        <Input type={type} value={value ?? ''} onChange={(event) => onChange(event.target.value)} />
    );

    switch (field.type) {
        case 'text':
        case 'oembed':
        case 'icon_picker':
            return text('text');
        case 'email':
            return text('email');
        case 'url':
            return text('url');
        case 'password':
            return text('password');
        case 'date_picker':
            return text('date');
        case 'date_time_picker':
            return (
                <Input
                    type="datetime-local"
                    value={(value ?? '').replace(' ', 'T')}
                    onChange={(event) => onChange(event.target.value)}
                />
            );
        case 'time_picker':
            return text('time');
        case 'color_picker':
            return (
                <div className="flex items-center gap-2">
                    <input
                        type="color"
                        value={value || '#000000'}
                        onChange={(event) => onChange(event.target.value)}
                        className="h-9 w-12 rounded border border-zinc-300"
                    />
                    {text('text')}
                </div>
            );
        case 'number':
        case 'range':
            return (
                <Input
                    type="number"
                    min={field.min}
                    max={field.max}
                    value={value ?? ''}
                    onChange={(event) => onChange(event.target.value === '' ? null : Number(event.target.value))}
                />
            );
        case 'textarea':
            return <Textarea value={value ?? ''} onChange={(event) => onChange(event.target.value)} />;
        case 'wysiwyg':
            return <RichText value={value ?? ''} onChange={onChange} />;
        case 'true_false':
            return <Checkbox label={field.message ?? 'Yes'} checked={Boolean(value)} onChange={onChange} />;
        case 'select':
        case 'radio':
        case 'button_group':
            if (field.multiple) {
                return <Choices field={field} value={value} onChange={onChange} />;
            }

            return (
                <Select value={value ?? ''} onChange={(value) => onChange(value || null)}>
                    <option value="">Choose…</option>
                    {(field.choices ?? []).map((choice) => (
                        <option key={choice.value} value={choice.value}>
                            {choice.label}
                        </option>
                    ))}
                </Select>
            );
        case 'checkbox':
            return <Choices field={field} value={value} onChange={onChange} />;
        case 'image':
        case 'file':
            return <MediaPicker value={value} onChange={onChange} />;
        case 'gallery':
            return <MediaPicker multiple value={value} onChange={onChange} />;
        case 'relationship':
            return <EntryPicker multiple postTypes={field.post_type} value={value} onChange={onChange} />;
        case 'post_object':
        case 'page_link':
            return (
                <EntryPicker
                    multiple={Boolean(field.multiple)}
                    postTypes={field.post_type}
                    value={value}
                    onChange={onChange}
                />
            );
        case 'form':
            return <FormPicker value={value} onChange={onChange} />;
        case 'user':
            return <UserPicker multiple={Boolean(field.multiple)} value={value} onChange={onChange} />;
        case 'link':
            return <LinkInput value={value} onChange={onChange} />;
        case 'group':
            return (
                <Nested>
                    <FieldSet fields={field.sub_fields ?? []} values={value ?? {}} onChange={onChange} />
                </Nested>
            );
        case 'repeater':
            return <Repeater field={field} rows={Array.isArray(value) ? value : []} onChange={onChange} />;
        case 'flexible_content':
            return <Flexible field={field} rows={Array.isArray(value) ? value : []} onChange={onChange} />;
        default:
            return <JsonInput value={value} onChange={onChange} />;
    }
}

function Nested({ children }: { children: ReactNode }) {
    return <div className="rounded-md border border-zinc-200 bg-zinc-50/60 p-3">{children}</div>;
}

function Choices({ field, value, onChange }: { field: FieldDefinition; value: Json; onChange: (value: Json) => void }) {
    const chosen: string[] = Array.isArray(value) ? value : value ? [value] : [];

    return (
        <div className="flex flex-wrap gap-x-5 gap-y-2">
            {(field.choices ?? []).map((choice) => (
                <Checkbox
                    key={choice.value}
                    label={choice.label}
                    checked={chosen.includes(choice.value)}
                    onChange={(on) =>
                        onChange(on ? [...chosen, choice.value] : chosen.filter((item) => item !== choice.value))
                    }
                />
            ))}
        </div>
    );
}

function RowTools({
    index,
    count,
    onMove,
    onRemove,
}: {
    index: number;
    count: number;
    onMove: (to: number) => void;
    onRemove: () => void;
}) {
    return (
        <div className="flex gap-1">
            <Button variant="ghost" disabled={index === 0} onClick={() => onMove(index - 1)} aria-label="Move up">
                ↑
            </Button>
            <Button
                variant="ghost"
                disabled={index === count - 1}
                onClick={() => onMove(index + 1)}
                aria-label="Move down"
            >
                ↓
            </Button>
            <Button variant="ghost" onClick={onRemove} aria-label="Remove">
                ✕
            </Button>
        </div>
    );
}

export function moved<T>(items: T[], from: number, to: number): T[] {
    const next = [...items];
    const [item] = next.splice(from, 1);
    next.splice(to, 0, item);

    return next;
}

function Repeater({
    field,
    rows,
    onChange,
}: {
    field: FieldDefinition;
    rows: Values[];
    onChange: (rows: Values[]) => void;
}) {
    return (
        <div className="flex flex-col gap-2">
            {rows.map((row, index) => (
                <Nested key={index}>
                    <div className="mb-2 flex items-center justify-between">
                        <span className="text-xs font-medium text-zinc-500">Row {index + 1}</span>
                        <RowTools
                            index={index}
                            count={rows.length}
                            onMove={(to) => onChange(moved(rows, index, to))}
                            onRemove={() => onChange(rows.filter((_, at) => at !== index))}
                        />
                    </div>
                    <FieldSet
                        fields={field.sub_fields ?? []}
                        values={row}
                        onChange={(values) => onChange(rows.map((existing, at) => (at === index ? values : existing)))}
                    />
                </Nested>
            ))}
            <div>
                <Button onClick={() => onChange([...rows, {}])}>{field.button_label || 'Add row'}</Button>
            </div>
        </div>
    );
}

function Flexible({
    field,
    rows,
    onChange,
}: {
    field: FieldDefinition;
    rows: Values[];
    onChange: (rows: Values[]) => void;
}) {
    const layouts = field.layouts ?? [];
    const [choosing, setChoosing] = useState(false);
    const [collapsed, setCollapsed] = useState<number[]>([]);

    const reorder = (next: Values[]) => {
        setCollapsed([]);
        onChange(next);
    };

    return (
        <div className="flex flex-col gap-2">
            {rows.map((row, index) => {
                const layout = layouts.find((candidate) => candidate.name === row.acf_fc_layout);
                const closed = collapsed.includes(index);

                return (
                    <div key={index} className="overflow-hidden rounded-md border border-zinc-200 bg-white">
                        <div className="flex items-center justify-between gap-2 border-l-4 border-l-emerald-500 bg-zinc-100 py-1.5 pr-2 pl-3">
                            <button
                                type="button"
                                aria-expanded={!closed}
                                className="flex min-w-0 flex-1 items-center gap-3 text-left"
                                onClick={() =>
                                    setCollapsed(
                                        closed ? collapsed.filter((at) => at !== index) : [...collapsed, index],
                                    )
                                }
                            >
                                <LayoutThumbnail
                                    id={layout?.acfe_flexible_thumbnail}
                                    label={layout?.label}
                                    className="h-8 w-12 shrink-0 rounded"
                                />
                                <span className="truncate text-sm font-semibold text-zinc-800">
                                    {layout?.label || row.acf_fc_layout}
                                </span>
                                <span className="text-xs text-zinc-500">{closed ? 'Show' : 'Hide'}</span>
                            </button>
                            <div className="flex gap-1">
                                <Button
                                    variant="ghost"
                                    aria-label="Duplicate"
                                    title="Duplicate"
                                    onClick={() =>
                                        reorder([
                                            ...rows.slice(0, index + 1),
                                            structuredClone(row),
                                            ...rows.slice(index + 1),
                                        ])
                                    }
                                >
                                    ⧉
                                </Button>
                                <RowTools
                                    index={index}
                                    count={rows.length}
                                    onMove={(to) => reorder(moved(rows, index, to))}
                                    onRemove={() => reorder(rows.filter((_, at) => at !== index))}
                                />
                            </div>
                        </div>
                        {!closed && (
                            <div className="border-t border-zinc-200 p-3">
                                <FieldSet
                                    fields={layout?.sub_fields ?? []}
                                    values={row}
                                    onChange={(values) =>
                                        onChange(
                                            rows.map((existing, at) =>
                                                at === index
                                                    ? { ...values, acf_fc_layout: row.acf_fc_layout }
                                                    : existing,
                                            ),
                                        )
                                    }
                                />
                            </div>
                        )}
                    </div>
                );
            })}
            <div>
                <Button onClick={() => setChoosing(true)}>+ {field.button_label || 'Add layout'}</Button>
            </div>
            {choosing && (
                <LayoutChooser
                    layouts={layouts}
                    onClose={() => setChoosing(false)}
                    onPick={(layout) => {
                        onChange([...rows, { acf_fc_layout: layout.name }]);
                        setChoosing(false);
                    }}
                />
            )}
        </div>
    );
}

function LayoutChooser({
    layouts,
    onPick,
    onClose,
}: {
    layouts: Layout[];
    onPick: (layout: Layout) => void;
    onClose: () => void;
}) {
    const [search, setSearch] = useState('');
    const [category, setCategory] = useState<string | null>(null);
    const categories = [...new Set(layouts.flatMap((layout) => layout.acfe_flexible_category ?? []))].sort();
    const words = search.toLowerCase().split(/\s+/).filter(Boolean);
    const matches = layouts.filter((layout) => {
        const haystack = `${layout.label} ${layout.name}`.toLowerCase();

        return (
            words.every((word) => haystack.includes(word)) &&
            (category === null || (layout.acfe_flexible_category ?? []).includes(category))
        );
    });

    return (
        <Modal title="Add a layout" onClose={onClose} wide>
            <div className="flex flex-col gap-3">
                <Input
                    autoFocus
                    placeholder="Search layouts…"
                    aria-label="Search layouts"
                    value={search}
                    onChange={(event) => setSearch(event.target.value)}
                />
                {categories.length > 0 && (
                    <div className="flex flex-wrap gap-1.5">
                        {[null, ...categories].map((name) => (
                            <button
                                key={name ?? ''}
                                type="button"
                                aria-pressed={category === name}
                                onClick={() => setCategory(name)}
                                className={`rounded-full px-3 py-1 text-xs font-medium ${category === name ? 'bg-emerald-700 text-white' : 'bg-zinc-100 text-zinc-700 hover:bg-zinc-200'}`}
                            >
                                {name ?? 'All'}
                            </button>
                        ))}
                    </div>
                )}
                <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-4">
                    {matches.map((layout) => (
                        <button
                            key={layout.key || layout.name}
                            type="button"
                            onClick={() => onPick(layout)}
                            className="overflow-hidden rounded-md border border-zinc-200 bg-white text-left hover:border-emerald-600 hover:shadow focus-visible:ring-2 focus-visible:ring-emerald-600 focus-visible:outline-none"
                        >
                            <LayoutThumbnail
                                id={layout.acfe_flexible_thumbnail}
                                label={layout.label}
                                className="aspect-video w-full text-2xl"
                            />
                            <span className="block truncate border-t border-zinc-200 px-2.5 py-2 text-sm font-medium text-zinc-800">
                                {layout.label || layout.name}
                            </span>
                        </button>
                    ))}
                </div>
                {matches.length === 0 && <p className="py-6 text-center text-sm text-zinc-500">No layouts match.</p>}
            </div>
        </Modal>
    );
}

/** The picture chosen for a layout, or its initial when it has none. */
export function LayoutThumbnail({ id, label, className }: { id: Json; label?: string; className?: string }) {
    const chosen = ids(id);
    const media = useRecords(chosen, (media) => `/media/${media}`)[chosen[0]];

    if (media?.mime_type?.startsWith('image/')) {
        return (
            <img
                src={media.sizes?.small?.url ?? media.url}
                alt=""
                loading="lazy"
                className={`object-cover ${className ?? ''}`}
            />
        );
    }

    return (
        <span className={`flex items-center justify-center bg-zinc-200 font-semibold text-zinc-500 ${className ?? ''}`}>
            {(label || '?').charAt(0).toUpperCase()}
        </span>
    );
}

function LinkInput({ value, onChange }: { value: Json; onChange: (value: Json) => void }) {
    const link = value && typeof value === 'object' ? value : { url: '', title: '', target: '' };
    const set = (patch: Values) => onChange({ ...link, ...patch });

    return (
        <div className="grid gap-2 sm:grid-cols-[2fr_1fr_auto]">
            <Input placeholder="URL" value={link.url ?? ''} onChange={(event) => set({ url: event.target.value })} />
            <Input
                placeholder="Link text"
                value={link.title ?? ''}
                onChange={(event) => set({ title: event.target.value })}
            />
            <Checkbox
                label="New tab"
                checked={link.target === '_blank'}
                onChange={(on) => set({ target: on ? '_blank' : '' })}
            />
        </div>
    );
}

function JsonInput({ value, onChange }: { value: Json; onChange: (value: Json) => void }) {
    const [text, setText] = useState(() =>
        value === null || value === undefined ? '' : JSON.stringify(value, null, 2),
    );
    const [broken, setBroken] = useState(false);

    return (
        <Textarea
            className={`font-mono ${broken ? 'border-red-400' : ''}`}
            value={text}
            placeholder="JSON"
            onChange={(event) => {
                setText(event.target.value);

                try {
                    onChange(event.target.value.trim() === '' ? null : JSON.parse(event.target.value));
                    setBroken(false);
                } catch {
                    setBroken(true);
                }
            }}
        />
    );
}

const tools: [string, string, string?][] = [
    ['B', 'bold'],
    ['I', 'italic'],
    ['H2', 'formatBlock', 'h2'],
    ['H3', 'formatBlock', 'h3'],
    ['¶', 'formatBlock', 'p'],
    ['• List', 'insertUnorderedList'],
    ['1. List', 'insertOrderedList'],
    ['❝', 'formatBlock', 'blockquote'],
];

/** A small rich text editor that reads and writes HTML, with a source view. */
export function RichText({
    value,
    onChange,
    tall,
}: {
    value: string;
    onChange: (value: string) => void;
    tall?: boolean;
}) {
    const editor = useRef<HTMLDivElement>(null);
    const [source, setSource] = useState(false);

    useEffect(() => {
        if (editor.current && editor.current.innerHTML !== value) {
            editor.current.innerHTML = value;
        }
    }, [value, source]);

    const command = (name: string, argument?: string) => {
        editor.current?.focus();
        // The only built-in way to edit rich text without shipping an editor library.
        // oxlint-disable-next-line typescript/no-deprecated
        document.execCommand(name, false, argument);
        onChange(editor.current?.innerHTML ?? '');
    };

    return (
        <div className="overflow-hidden rounded-md border border-zinc-300 bg-white">
            <div className="flex flex-wrap items-center gap-1 border-b border-zinc-200 bg-zinc-50 p-1">
                {!source &&
                    tools.map(([label, name, argument]) => (
                        <Button
                            key={label}
                            variant="ghost"
                            className="px-2 py-1"
                            onClick={() => command(name, argument)}
                        >
                            {label}
                        </Button>
                    ))}
                {!source && (
                    <Button
                        variant="ghost"
                        className="px-2 py-1"
                        onClick={async () => {
                            // The dialog takes the focus, so the selected text is kept and put back.
                            const selection = window.getSelection();
                            const range = selection?.rangeCount ? selection.getRangeAt(0) : null;
                            const url = await askFor({
                                title: 'Add a link',
                                label: 'Link URL',
                                placeholder: 'https://',
                                confirmLabel: 'Add link',
                            });

                            if (url) {
                                if (range) {
                                    selection?.removeAllRanges();
                                    selection?.addRange(range);
                                }
                                command('createLink', url);
                            }
                        }}
                    >
                        Link
                    </Button>
                )}
                <Button variant="ghost" className="ml-auto px-2 py-1" onClick={() => setSource(!source)}>
                    {source ? 'Visual' : 'HTML'}
                </Button>
            </div>
            {source ? (
                <textarea
                    className={`block w-full p-3 font-mono text-sm outline-none ${tall ? 'min-h-96' : 'min-h-40'}`}
                    value={value}
                    onChange={(event) => onChange(event.target.value)}
                />
            ) : (
                <div
                    ref={editor}
                    contentEditable
                    suppressContentEditableWarning
                    className={`rich-text p-3 text-sm outline-none ${tall ? 'min-h-96' : 'min-h-40'}`}
                    onInput={(event) => onChange(event.currentTarget.innerHTML)}
                />
            )}
        </div>
    );
}

function ids(value: Json): number[] {
    if (Array.isArray(value)) {
        return value.map(Number).filter(Boolean);
    }

    return value ? [Number(value)] : [];
}

/** Looks up the records behind stored ids, so a picker can show what was chosen. */
function useRecords(chosen: number[], path: (id: number) => string): Record<number, Json> {
    const [records, setRecords] = useState<Record<number, Json>>({});
    const wanted = chosen.join(',');

    useEffect(() => {
        for (const id of chosen) {
            if (!(id in records)) {
                api('GET', path(id)).then(
                    (loaded) => setRecords((current) => ({ ...current, [id]: loaded.data })),
                    () => setRecords((current) => ({ ...current, [id]: null })),
                );
            }
        }
        // oxlint-disable-next-line react-hooks/exhaustive-deps
    }, [wanted]);

    return records;
}

export function MediaPicker({
    value,
    onChange,
    multiple,
}: {
    value: Json;
    onChange: (value: Json) => void;
    multiple?: boolean;
}) {
    const chosen = ids(value);
    const records = useRecords(chosen, (id) => `/media/${id}`);
    const [open, setOpen] = useState(false);
    const { run, busy } = useAction();
    const remove = (id: number) => onChange(multiple ? chosen.filter((item) => item !== id) : null);
    const upload = (files: File[]) => {
        if (files.length > 0) {
            void run(async () => {
                const uploaded = await uploadMedia(multiple ? files : files.slice(0, 1));
                onChange(multiple ? [...chosen, ...uploaded.map((media) => media.id)] : uploaded[0].id);
            }, 'Uploaded.');
        }
    };

    return (
        <FileDrop
            onFiles={upload}
            label={multiple ? 'Drop files to upload' : 'Drop a file to upload'}
            className="flex flex-col gap-2 rounded-md border border-dashed border-zinc-300 p-2.5"
        >
            {chosen.length > 0 && (
                <div className="flex flex-wrap gap-2">
                    {chosen.map((id) => (
                        <div
                            key={id}
                            className="relative w-28 overflow-hidden rounded-md border border-zinc-200 bg-white"
                        >
                            <MediaThumb media={records[id]} />
                            <p className="truncate px-1.5 py-1 text-xs text-zinc-600">
                                {records[id]?.filename ?? `#${id}`}
                            </p>
                            <button
                                type="button"
                                aria-label="Remove"
                                onClick={() => remove(id)}
                                className="absolute top-1 right-1 rounded-full bg-white/90 px-1.5 text-xs shadow"
                            >
                                ✕
                            </button>
                        </div>
                    ))}
                </div>
            )}
            <div className="flex flex-wrap items-center gap-3">
                <Button onClick={() => setOpen(true)} disabled={busy}>
                    {busy ? 'Uploading…' : multiple ? 'Add media' : chosen.length > 0 ? 'Replace' : 'Choose media'}
                </Button>
                <span className="text-xs text-zinc-500">or drop {multiple ? 'files' : 'a file'} here</span>
            </div>
            {open && (
                <MediaLibrary
                    onClose={() => setOpen(false)}
                    onPick={(media) => {
                        onChange(multiple ? [...chosen.filter((id) => id !== media.id), media.id] : media.id);
                        if (!multiple) {
                            setOpen(false);
                        }
                    }}
                />
            )}
        </FileDrop>
    );
}

export function MediaThumb({ media }: { media: Json }) {
    if (media?.mime_type?.startsWith('image/')) {
        return (
            <img
                src={media.sizes?.thumbnail?.url ?? media.url}
                alt={media.alt ?? ''}
                loading="lazy"
                className="aspect-square w-full object-cover"
            />
        );
    }

    return (
        <div className="flex aspect-square w-full items-center justify-center bg-zinc-100 text-xs text-zinc-500">
            {media?.mime_type ?? 'File'}
        </div>
    );
}

export async function uploadMedia(files: FileList | File[]): Promise<Json[]> {
    const uploaded = [];

    for (const file of Array.from(files)) {
        const form = new FormData();
        form.append('file', file);
        uploaded.push((await api('POST', '/media', form)).data);
    }

    return uploaded;
}

function carriesFiles(event: { dataTransfer: DataTransfer | null }): boolean {
    return Array.from(event.dataTransfer?.types ?? []).includes('Files');
}

/** An area that takes files dragged in from the desktop. */
export function FileDrop({
    onFiles,
    children,
    className,
    label = 'Drop files to upload',
}: {
    onFiles: (files: File[]) => void;
    children: ReactNode;
    className?: string;
    label?: string;
}) {
    const [over, setOver] = useState(false);
    const depth = useRef(0);

    return (
        <div
            className={`relative ${className ?? ''}`}
            onDragEnter={(event) => {
                if (carriesFiles(event)) {
                    depth.current += 1;
                    setOver(true);
                }
            }}
            onDragLeave={(event) => {
                if (carriesFiles(event)) {
                    depth.current = Math.max(depth.current - 1, 0);
                    setOver(depth.current > 0);
                }
            }}
            onDragOver={(event) => {
                if (carriesFiles(event)) {
                    event.preventDefault();
                }
            }}
            onDrop={(event) => {
                if (carriesFiles(event)) {
                    event.preventDefault();
                    event.stopPropagation();
                    depth.current = 0;
                    setOver(false);
                    onFiles(Array.from(event.dataTransfer.files));
                }
            }}
        >
            {children}
            {over && (
                <div className="pointer-events-none absolute inset-0 z-10 flex items-center justify-center rounded-md border-2 border-dashed border-emerald-600 bg-emerald-50/90 text-sm font-medium text-emerald-900">
                    {label}
                </div>
            )}
        </div>
    );
}

/** Takes files dropped anywhere in the window for as long as the screen is shown. */
export function useWindowFileDrop(onFiles: (files: File[]) => void): boolean {
    const [over, setOver] = useState(false);
    const latest = useRef(onFiles);
    latest.current = onFiles;

    useEffect(() => {
        let depth = 0;
        const enter = (event: DragEvent) => {
            if (carriesFiles(event)) {
                depth += 1;
                setOver(true);
            }
        };
        const leave = (event: DragEvent) => {
            if (carriesFiles(event)) {
                depth = Math.max(depth - 1, 0);
                setOver(depth > 0);
            }
        };
        const hover = (event: DragEvent) => {
            if (carriesFiles(event)) {
                event.preventDefault();
            }
        };
        const drop = (event: DragEvent) => {
            if (carriesFiles(event)) {
                event.preventDefault();
                depth = 0;
                setOver(false);
                latest.current(Array.from(event.dataTransfer?.files ?? []));
            }
        };

        window.addEventListener('dragenter', enter);
        window.addEventListener('dragleave', leave);
        window.addEventListener('dragover', hover);
        window.addEventListener('drop', drop);

        return () => {
            window.removeEventListener('dragenter', enter);
            window.removeEventListener('dragleave', leave);
            window.removeEventListener('dragover', hover);
            window.removeEventListener('drop', drop);
        };
    }, []);

    return over;
}

function MediaLibrary({ onClose, onPick }: { onClose: () => void; onPick: (media: Json) => void }) {
    const [search, setSearch] = useState('');
    const [items, setItems] = useState<Json[]>([]);
    const [version, setVersion] = useState(0);
    const { run, busy } = useAction();

    useEffect(() => {
        let current = true;
        void api('GET', `/media${query({ search, per_page: 60 })}`).then((loaded) => current && setItems(loaded.data));

        return () => {
            current = false;
        };
    }, [search, version]);

    const upload = (files: File[]) => {
        if (files.length > 0) {
            void run(async () => {
                await uploadMedia(files);
                setVersion((value) => value + 1);
            }, 'Uploaded.');
        }
    };

    return (
        <Modal wide title="Media library" onClose={onClose}>
            <div className="flex flex-wrap items-center gap-2">
                <Input
                    className="max-w-xs"
                    placeholder="Search…"
                    value={search}
                    onChange={(event) => setSearch(event.target.value)}
                />
                <label className="inline-flex cursor-pointer items-center rounded-md border border-zinc-300 px-3 py-2 text-sm font-medium hover:bg-zinc-50">
                    {busy ? 'Uploading…' : 'Upload'}
                    <input
                        type="file"
                        multiple
                        className="hidden"
                        onChange={(event) => upload(Array.from(event.target.files ?? []))}
                    />
                </label>
            </div>
            <FileDrop onFiles={upload} className="min-h-40">
                <div className="grid max-h-[60vh] grid-cols-3 gap-2 overflow-y-auto sm:grid-cols-5">
                    {items.map((media) => (
                        <button
                            key={media.id}
                            type="button"
                            onClick={() => onPick(media)}
                            className="overflow-hidden rounded-md border border-zinc-200 text-left hover:ring-2 hover:ring-emerald-600"
                        >
                            <MediaThumb media={media} />
                            <p className="truncate px-1.5 py-1 text-xs text-zinc-600">{media.filename}</p>
                        </button>
                    ))}
                </div>
                {items.length === 0 && (
                    <p className="py-10 text-center text-sm text-zinc-500">
                        No media found. Drop files here to upload.
                    </p>
                )}
            </FileDrop>
        </Modal>
    );
}

interface PickerProps {
    value: Json;
    onChange: (value: Json) => void;
    multiple?: boolean;
}

function RecordPicker({
    value,
    onChange,
    multiple,
    recordPath,
    searchPath,
    label,
}: PickerProps & {
    recordPath: (id: number) => string;
    searchPath: (search: string) => string;
    label: (record: Json) => string;
}) {
    const chosen = ids(value);
    const records = useRecords(chosen, recordPath);
    const [search, setSearch] = useState('');
    const [results, setResults] = useState<Json[]>([]);

    useEffect(() => {
        if (search.trim() === '') {
            setResults([]);

            return;
        }

        let current = true;
        const timer = window.setTimeout(() => {
            void api('GET', searchPath(search)).then((loaded) => current && setResults(loaded.data));
        }, 200);

        return () => {
            current = false;
            window.clearTimeout(timer);
        };
        // oxlint-disable-next-line react-hooks/exhaustive-deps
    }, [search]);

    return (
        <div className="flex flex-col gap-2">
            {chosen.map((id, index) => (
                <div
                    key={id}
                    className="flex items-center justify-between rounded-md border border-zinc-200 bg-white px-3 py-1.5 text-sm"
                >
                    <span>{records[id] ? label(records[id]) : `#${id}`}</span>
                    {multiple ? (
                        <RowTools
                            index={index}
                            count={chosen.length}
                            onMove={(to) => onChange(moved(chosen, index, to))}
                            onRemove={() => onChange(chosen.filter((item) => item !== id))}
                        />
                    ) : (
                        <Button variant="ghost" onClick={() => onChange(null)} aria-label="Remove">
                            ✕
                        </Button>
                    )}
                </div>
            ))}
            <div className="relative">
                <Input
                    placeholder="Search to add…"
                    value={search}
                    onChange={(event) => setSearch(event.target.value)}
                />
                {results.length > 0 && (
                    <ul className="absolute z-10 mt-1 max-h-60 w-full overflow-y-auto rounded-md border border-zinc-200 bg-white shadow-lg">
                        {results
                            .filter((record) => !chosen.includes(record.id))
                            .map((record) => (
                                <li key={record.id}>
                                    <button
                                        type="button"
                                        className="block w-full px-3 py-2 text-left text-sm hover:bg-zinc-50"
                                        onClick={() => {
                                            onChange(multiple ? [...chosen, record.id] : record.id);
                                            setSearch('');
                                        }}
                                    >
                                        {label(record)}
                                    </button>
                                </li>
                            ))}
                    </ul>
                )}
            </div>
        </div>
    );
}

export function EntryPicker({ postTypes, ...props }: PickerProps & { postTypes?: string[] }) {
    const only = postTypes?.length === 1 ? postTypes[0] : undefined;

    return (
        <RecordPicker
            {...props}
            recordPath={(id) => `/entries/${id}`}
            searchPath={(search) => `/entries${query({ search, post_type: only, per_page: 10 })}`}
            label={(entry) => `${entry.title} (${entry.post_type})`}
        />
    );
}

export function UserPicker(props: PickerProps) {
    return (
        <RecordPicker
            {...props}
            recordPath={(id) => `/users/${id}`}
            searchPath={(search) => `/users${query({ search, per_page: 10 })}`}
            label={(user) => `${user.name} (${user.email})`}
        />
    );
}

/** Picks one of the site's forms, for pages that embed one. */
export function FormPicker({ value, onChange }: PickerProps) {
    const [forms, setForms] = useState<Json[] | null>(null);

    useEffect(() => {
        void api('GET', '/forms?per_page=200').then((loaded) => setForms(loaded.data));
    }, []);

    const chosen = ids(value)[0];

    return (
        <div className="flex items-center gap-2">
            <Select
                className="flex-1"
                value={chosen ? String(chosen) : ''}
                placeholder={forms === null ? 'Loading forms…' : forms.length ? 'Choose a form…' : 'No forms yet'}
                onChange={(picked) => onChange(picked ? Number(picked) : null)}
            >
                {(forms ?? []).map((form) => (
                    <option key={form.id} value={String(form.id)}>
                        {form.active ? form.title : `${form.title} (off)`}
                    </option>
                ))}
            </Select>
            {chosen ? (
                <>
                    <a href={`/admin/forms/${chosen}`} className="text-sm text-emerald-800 hover:underline">
                        Edit
                    </a>
                    <Button variant="ghost" onClick={() => onChange(null)} aria-label="Remove">
                        ✕
                    </Button>
                </>
            ) : null}
        </div>
    );
}
