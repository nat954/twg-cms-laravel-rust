import { Link, router } from '@inertiajs/react';
import { useEffect, useState, type DragEvent, type ReactNode } from 'react';
import { api, type Json } from '../api';
import { moved } from '../fields';
import { allows, useSession } from '../session';
import {
    askFor,
    Badge,
    Button,
    Card,
    Checkbox,
    confirmAction,
    Input,
    Labeled,
    Loading,
    PageHeader,
    Select,
    Table,
    Textarea,
    useAction,
    useLoad,
} from '../ui';

export interface FormField {
    id: string;
    type: string;
    label: string;
    name: string;
    description?: string;
    placeholder?: string;
    required?: boolean;
    error_message?: string;
    default_value?: Json;
    choices?: { value: string; label: string }[];
    multiple?: boolean;
    min?: number | null;
    max?: number | null;
    max_length?: number | null;
    pattern?: string;
    pattern_message?: string;
    allowed_extensions?: string[];
    max_file_size?: number | null;
    max_files?: number | null;
    content?: string;
    width?: string;
    css_class?: string;
    next_label?: string;
    previous_label?: string;
    conditions?: Logic | null;
}

export interface Rule {
    field: string;
    operator: string;
    value: string;
}

export interface Logic {
    action: 'show' | 'hide';
    match: 'all' | 'any';
    rules: Rule[];
}

const palette: [string, [string, string, string][]][] = [
    [
        'Standard fields',
        [
            ['text', 'Single line', 'M4 10h12'],
            ['textarea', 'Paragraph', 'M4 6h12M4 10h12M4 14h7'],
            ['select', 'Dropdown', 'M3.5 6.5h13v7h-13zM12 9l1.5 1.5L15 9'],
            ['radio', 'Radio buttons', 'M7 7a2 2 0 1 0 0-.01M7 13a2 2 0 1 0 0-.01M11 7h5M11 13h5'],
            ['checkbox', 'Checkboxes', 'M4 5h4v4H4zM4 11h4v4H4zM11 7h5M11 13h5M5 7l1 1 1.5-2'],
            ['number', 'Number', 'M7 4 6 16M13 4l-1 12M4 8h12M4 12h12'],
            ['hidden', 'Hidden', 'M3 10s2.5-5 7-5 7 5 7 5-2.5 5-7 5-7-5-7-5zM4 16 16 4'],
        ],
    ],
    [
        'Advanced fields',
        [
            ['name', 'Name', 'M10 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM4.5 17c0-3 2.5-5 5.5-5s5.5 2 5.5 5'],
            ['email', 'Email', 'M3.5 5.5h13v9h-13zM3.5 6l6.5 5 6.5-5'],
            ['phone', 'Phone', 'M6 3h8v14H6zM9 14.5h2'],
            ['address', 'Address', 'M10 17s5-4.5 5-8.5a5 5 0 0 0-10 0C5 12.5 10 17 10 17zM10 10a1.5 1.5 0 1 0 0-3'],
            [
                'url',
                'Website',
                'M8.5 11.5 11.5 8.5M7 9.5 5.5 11a2.5 2.5 0 0 0 3.5 3.5l1.5-1.5M13 10.5l1.5-1.5A2.5 2.5 0 0 0 11 5.5L9.5 7',
            ],
            ['date', 'Date', 'M4 5.5h12v10H4zM4 8.5h12M7.5 3.5v3M12.5 3.5v3'],
            ['time', 'Time', 'M10 17a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM10 6.5V10l2.5 1.5'],
            ['file', 'File upload', 'M10 13V4M6.5 7.5 10 4l3.5 3.5M4 13v3h12v-3'],
            ['consent', 'Consent', 'M4 4h12v12H4zM7 10l2 2 4-4'],
        ],
    ],
    [
        'Layout',
        [
            ['section', 'Section', 'M4 6h12M4 10h8M4 14h12'],
            ['page', 'Page break', 'M4 4h12v4H4zM4 12h12v4H4zM2 10h16'],
            ['html', 'HTML', 'm7 6-4 4 4 4M13 6l4 4-4 4'],
        ],
    ],
];

const typeNames: Record<string, string> = Object.fromEntries(
    palette.flatMap(([, types]) => types.map(([type, label]) => [type, label])),
);

const choiceTypes = ['select', 'radio', 'checkbox'];
const textTypes = ['text', 'textarea', 'email', 'phone', 'number', 'url', 'date', 'time', 'select'];
const layoutTypes = ['section', 'page', 'html'];

const operators: [string, string][] = [
    ['is', 'is'],
    ['is_not', 'is not'],
    ['contains', 'contains'],
    ['not_contains', 'does not contain'],
    ['starts_with', 'starts with'],
    ['ends_with', 'ends with'],
    ['greater_than', 'is greater than'],
    ['less_than', 'is less than'],
    ['is_empty', 'is empty'],
    ['is_not_empty', 'is not empty'],
];

function nameFrom(label: string): string {
    return label
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '_')
        .replace(/^_+|_+$/g, '')
        .slice(0, 60);
}

function freshId(): string {
    return Math.random().toString(36).slice(2, 10);
}

function uniqueName(base: string, fields: FormField[], except?: string): string {
    const taken = new Set(fields.filter((field) => field.id !== except).map((field) => field.name));
    let name = base || 'field';
    let number = 2;

    while (taken.has(name)) {
        name = `${base || 'field'}_${number}`;
        number += 1;
    }

    return name;
}

function newField(type: string, fields: FormField[]): FormField {
    const label =
        type === 'consent'
            ? 'I agree to the privacy policy'
            : type === 'page'
              ? ''
              : type === 'section'
                ? 'Section heading'
                : (typeNames[type] ?? 'Untitled');
    const field: FormField = { id: freshId(), type, label, name: '' };

    if (!layoutTypes.includes(type)) {
        field.name = uniqueName(nameFrom(label), fields);
    }
    if (choiceTypes.includes(type)) {
        field.choices = ['First choice', 'Second choice', 'Third choice'].map((choice) => ({
            value: choice,
            label: choice,
        }));
    }
    if (type === 'html') {
        field.content = '<p>Text or markup shown between fields.</p>';
    }

    return field;
}

/* ---------------------------------------------------------------- Logic */

function textsOf(value: Json): string[] {
    if (value === null || value === undefined || value === false) {
        return [];
    }
    if (value === true) {
        return ['1'];
    }
    if (Array.isArray(value)) {
        return value.flatMap(textsOf);
    }
    if (typeof value === 'object') {
        const joined = Object.values(value).flatMap(textsOf).join(' ');

        return joined ? [joined] : [];
    }
    const text = String(value).trim();

    return text ? [text] : [];
}

function ruleMatches(rule: Rule, value: Json): boolean {
    const texts = textsOf(value).map((text) => text.toLowerCase());
    const wanted = rule.value.trim().toLowerCase();
    const number = (text: string) => (text.trim() === '' ? NaN : Number(text));

    switch (rule.operator) {
        case 'is_not':
            return !texts.includes(wanted);
        case 'contains':
            return texts.some((text) => text.includes(wanted));
        case 'not_contains':
            return !texts.some((text) => text.includes(wanted));
        case 'starts_with':
            return texts.some((text) => text.startsWith(wanted));
        case 'ends_with':
            return texts.some((text) => text.endsWith(wanted));
        case 'greater_than':
            return texts.length > 0 && number(texts[0]) > number(wanted);
        case 'less_than':
            return texts.length > 0 && number(texts[0]) < number(wanted);
        case 'is_empty':
            return texts.length === 0;
        case 'is_not_empty':
            return texts.length > 0;
        default:
            return texts.includes(wanted);
    }
}

export function logicAllows(logic: Logic | null | undefined, values: Record<string, Json>): boolean {
    if (!logic || logic.rules.length === 0) {
        return true;
    }

    const results = logic.rules.map((rule) => ruleMatches(rule, values[rule.field]));
    const matched = logic.match === 'any' ? results.some(Boolean) : results.every(Boolean);

    return logic.action === 'hide' ? !matched : matched;
}

/** Which fields show, by ID. Mirrors the server: a hidden field counts as empty, and a hidden page hides its fields. */
function visibility(fields: FormField[], values: Record<string, Json>): Record<string, boolean> {
    const known = { ...values };
    const shown: Record<string, boolean> = {};
    let pageShown = true;

    for (const field of fields) {
        const own = logicAllows(field.conditions, known);

        if (field.type === 'page') {
            pageShown = own;
            shown[field.id] = own;
            continue;
        }

        shown[field.id] = own && pageShown;
        if (!shown[field.id] && field.name) {
            delete known[field.name];
        }
    }

    return shown;
}

function LogicEditor({
    logic,
    fields,
    onChange,
    subject,
}: {
    logic: Logic | null | undefined;
    fields: FormField[];
    onChange: (logic: Logic | null) => void;
    subject: string;
}) {
    const sources = fields.filter((field) => field.name && !layoutTypes.includes(field.type));

    if (!logic) {
        return (
            <div className="flex flex-col items-start gap-2">
                <p className="text-sm text-zinc-500">Always {subject === 'field' ? 'shown' : 'used'}.</p>
                <Button
                    disabled={sources.length === 0}
                    onClick={() =>
                        onChange({
                            action: 'show',
                            match: 'all',
                            rules: [{ field: sources[0]?.name ?? '', operator: 'is', value: '' }],
                        })
                    }
                >
                    Add conditional logic
                </Button>
            </div>
        );
    }

    const setRule = (index: number, patch: Partial<Rule>) =>
        onChange({ ...logic, rules: logic.rules.map((rule, at) => (at === index ? { ...rule, ...patch } : rule)) });

    return (
        <div className="flex flex-col gap-3">
            <div className="flex flex-wrap items-center gap-2 text-sm">
                <Select
                    className="w-28"
                    aria-label="Action"
                    value={logic.action}
                    onChange={(action) => onChange({ ...logic, action: action as Logic['action'] })}
                >
                    <option value="show">{subject === 'field' ? 'Show' : 'Use'}</option>
                    <option value="hide">{subject === 'field' ? 'Hide' : 'Skip'}</option>
                </Select>
                <span>this {subject} if</span>
                <Select
                    className="w-24"
                    aria-label="Match"
                    value={logic.match}
                    onChange={(match) => onChange({ ...logic, match: match as Logic['match'] })}
                >
                    <option value="all">all</option>
                    <option value="any">any</option>
                </Select>
                <span>of these match:</span>
            </div>
            {logic.rules.map((rule, index) => {
                const source = sources.find((field) => field.name === rule.field);
                const needsValue = rule.operator !== 'is_empty' && rule.operator !== 'is_not_empty';

                return (
                    <div
                        key={index}
                        className="relative flex flex-col gap-2 rounded-lg border border-zinc-200 bg-zinc-50/60 p-2 pr-10"
                    >
                        <Select aria-label="Field" value={rule.field} onChange={(field) => setRule(index, { field })}>
                            {sources.map((field) => (
                                <option key={field.id} value={field.name}>
                                    {field.label || field.name}
                                </option>
                            ))}
                        </Select>
                        <Select
                            aria-label="Operator"
                            value={rule.operator}
                            onChange={(operator) => setRule(index, { operator })}
                        >
                            {operators.map(([value, label]) => (
                                <option key={value} value={value}>
                                    {label}
                                </option>
                            ))}
                        </Select>
                        {needsValue && source?.choices?.length ? (
                            <Select
                                aria-label="Value"
                                value={rule.value}
                                onChange={(value) => setRule(index, { value })}
                            >
                                {source.choices.map((choice) => (
                                    <option key={choice.value} value={choice.value}>
                                        {choice.label}
                                    </option>
                                ))}
                            </Select>
                        ) : needsValue ? (
                            <Input
                                aria-label="Value"
                                value={rule.value}
                                placeholder={source?.type === 'consent' ? '1 when ticked' : 'Value'}
                                onChange={(event) => setRule(index, { value: event.target.value })}
                            />
                        ) : null}
                        <Button
                            variant="ghost"
                            className="absolute top-1.5 right-1 px-2"
                            aria-label="Remove rule"
                            onClick={() => {
                                const rules = logic.rules.filter((_, at) => at !== index);
                                onChange(rules.length ? { ...logic, rules } : null);
                            }}
                        >
                            ✕
                        </Button>
                    </div>
                );
            })}
            <div>
                <Button
                    onClick={() =>
                        onChange({
                            ...logic,
                            rules: [...logic.rules, { field: sources[0]?.name ?? '', operator: 'is', value: '' }],
                        })
                    }
                >
                    + Add rule
                </Button>
            </div>
        </div>
    );
}

/* ---------------------------------------------------------------- List */

export function Forms() {
    const session = useSession();
    const { data, error, reload } = useLoad('/forms?per_page=200');
    const { run } = useAction();
    const manages = allows(session, 'forms.manage');
    const readsEntries = allows(session, 'forms.entries');

    if (!data) {
        return <Loading error={error} />;
    }

    const add = async () => {
        const title = await askFor({
            title: 'New form',
            label: 'Form title',
            placeholder: 'Contact us',
            confirmLabel: 'Create form',
        });

        if (title) {
            await run(async () => {
                const created = await api('POST', '/forms', { title });
                router.visit(`/admin/forms/${created.data.id}`);
            });
        }
    };

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title="Forms"
                description="Build forms for your frontends to render, and read what visitors send."
                actions={
                    manages && (
                        <Button variant="primary" onClick={() => void add()}>
                            Add form
                        </Button>
                    )
                }
            />
            <Table
                rows={data.data}
                empty="No forms yet. Add one to start collecting enquiries."
                columns={[
                    {
                        label: 'Title',
                        render: (row) =>
                            manages ? (
                                <Link
                                    href={`/admin/forms/${row.id}`}
                                    className="font-medium text-emerald-800 hover:underline"
                                >
                                    {row.title}
                                </Link>
                            ) : (
                                <span className="font-medium">{row.title}</span>
                            ),
                    },
                    { label: 'Slug', render: (row) => <code className="text-xs">{row.slug}</code> },
                    { label: 'Fields', render: (row) => row.fields.filter((field: FormField) => field.name).length },
                    {
                        label: 'Entries',
                        render: (row) =>
                            readsEntries ? (
                                <Link
                                    href={`/admin/forms/${row.id}/entries`}
                                    className="inline-flex items-center gap-2 text-emerald-800 hover:underline"
                                >
                                    {row.entries_count}
                                    {row.unread_count > 0 && <Badge tone="amber">{row.unread_count} unread</Badge>}
                                </Link>
                            ) : (
                                row.entries_count
                            ),
                    },
                    {
                        label: 'Status',
                        render: (row) => (row.active ? <Badge tone="green">Active</Badge> : <Badge>Off</Badge>),
                    },
                    {
                        label: '',
                        className: 'text-right',
                        render: (row) =>
                            manages && (
                                <div className="flex justify-end gap-1">
                                    <Button
                                        variant="ghost"
                                        onClick={() =>
                                            void run(() => api('POST', `/forms/${row.id}/copies`), 'Duplicated.').then(
                                                reload,
                                            )
                                        }
                                    >
                                        Duplicate
                                    </Button>
                                    <Button
                                        variant="ghost"
                                        className="text-red-700"
                                        onClick={async () =>
                                            (await confirmAction({
                                                title: `Delete ${row.title}?`,
                                                message: `Its ${row.entries_count} entries and their uploaded files are deleted too. Pages that embed it show nothing.`,
                                                confirmLabel: 'Delete form',
                                                danger: true,
                                                typed: row.entries_count > 0 ? row.slug : undefined,
                                            })) &&
                                            void run(() => api('DELETE', `/forms/${row.id}`), 'Deleted.').then(reload)
                                        }
                                    >
                                        Delete
                                    </Button>
                                </div>
                            ),
                    },
                ]}
            />
        </div>
    );
}

/* ---------------------------------------------------------------- Builder */

type Tab = 'build' | 'settings' | 'confirmations' | 'notifications' | 'preview';

export function FormBuilder({ id }: { id: number }) {
    const { data, error } = useLoad(`/forms/${id}`);
    const [form, setForm] = useState<Json>(null);
    const [saved, setSaved] = useState<string>('');
    const [tab, setTab] = useState<Tab>('build');
    const { run, busy } = useAction();
    const readsEntries = allows(useSession(), 'forms.entries');

    useEffect(() => {
        if (data) {
            setForm(data.data);
            setSaved(JSON.stringify(data.data));
        }
    }, [data]);

    const dirty = form !== null && JSON.stringify(form) !== saved;

    useEffect(() => {
        if (!dirty) {
            return;
        }
        const warn = (event: BeforeUnloadEvent) => event.preventDefault();
        window.addEventListener('beforeunload', warn);

        return () => window.removeEventListener('beforeunload', warn);
    }, [dirty]);

    if (!form) {
        return <Loading error={error} />;
    }

    const set = (patch: Json) => setForm({ ...form, ...patch });
    const setSettings = (patch: Json) => set({ settings: { ...form.settings, ...patch } });

    const save = () =>
        run(async () => {
            const updated = await api('PUT', `/forms/${id}`, {
                title: form.title,
                slug: form.slug,
                description: form.description || null,
                active: form.active,
                fields: form.fields,
                settings: form.settings,
            });
            setForm(updated.data);
            setSaved(JSON.stringify(updated.data));
        }, 'Form saved.');

    const tabs: [Tab, string][] = [
        ['build', 'Fields'],
        ['settings', 'Settings'],
        ['confirmations', 'Confirmations'],
        ['notifications', 'Notifications'],
        ['preview', 'Preview'],
    ];

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title={form.title || 'Untitled form'}
                description={
                    <>
                        Frontends fetch it from <code className="text-xs">/api/v1/forms/{form.slug}</code>
                    </>
                }
                actions={
                    <>
                        <Link href="/admin/forms" className="text-sm text-zinc-600 hover:underline">
                            All forms
                        </Link>
                        {readsEntries && (
                            <Link
                                href={`/admin/forms/${id}/entries`}
                                className="rounded-lg px-3 py-2 text-sm font-medium text-zinc-700 hover:bg-zinc-100"
                            >
                                Entries ({form.entries_count})
                            </Link>
                        )}
                        <Button variant="primary" disabled={busy || !dirty} onClick={() => void save()}>
                            {dirty ? 'Save form' : 'Saved'}
                        </Button>
                    </>
                }
            />
            <nav className="flex gap-1 overflow-x-auto border-b border-zinc-200" role="tablist">
                {tabs.map(([value, label]) => (
                    <button
                        key={value}
                        type="button"
                        role="tab"
                        aria-selected={tab === value}
                        className={`-mb-px cursor-pointer border-b-2 px-3 py-2 text-sm font-medium whitespace-nowrap transition ${tab === value ? 'border-emerald-600 text-emerald-800' : 'border-transparent text-zinc-500 hover:text-zinc-800'}`}
                        onClick={() => setTab(value)}
                    >
                        {label}
                    </button>
                ))}
            </nav>
            {tab === 'build' && <FieldsBuilder fields={form.fields} onChange={(fields) => set({ fields })} />}
            {tab === 'settings' && <FormSettings form={form} set={set} setSettings={setSettings} />}
            {tab === 'confirmations' && (
                <Confirmations
                    confirmations={form.settings.confirmations ?? []}
                    fields={form.fields}
                    onChange={(confirmations) => setSettings({ confirmations })}
                />
            )}
            {tab === 'notifications' && (
                <Notifications
                    notifications={form.settings.notifications ?? []}
                    fields={form.fields}
                    onChange={(notifications) => setSettings({ notifications })}
                />
            )}
            {tab === 'preview' && <FormPreview form={form} />}
        </div>
    );
}

const DRAG_TYPE = 'application/x-form-field-type';
const DRAG_INDEX = 'application/x-form-field-index';

function FieldsBuilder({ fields, onChange }: { fields: FormField[]; onChange: (fields: FormField[]) => void }) {
    const [selected, setSelected] = useState<string | null>(fields[0]?.id ?? null);
    const [dropAt, setDropAt] = useState<number | null>(null);
    const current = fields.find((field) => field.id === selected) ?? null;

    const insert = (type: string, at: number) => {
        const field = newField(type, fields);
        const next = [...fields];
        next.splice(at, 0, field);
        onChange(next);
        setSelected(field.id);
    };

    const replace = (field: FormField) =>
        onChange(fields.map((existing) => (existing.id === field.id ? field : existing)));

    const drop = (event: DragEvent, at: number) => {
        event.preventDefault();
        setDropAt(null);
        const type = event.dataTransfer.getData(DRAG_TYPE);
        const from = event.dataTransfer.getData(DRAG_INDEX);

        if (type) {
            insert(type, at);
        } else if (from !== '') {
            const index = Number(from);
            onChange(moved(fields, index, at > index ? at - 1 : at));
        }
    };

    const over = (event: DragEvent, index: number) => {
        event.preventDefault();
        const box = event.currentTarget.getBoundingClientRect();
        setDropAt(event.clientY < box.top + box.height / 2 ? index : index + 1);
    };

    let page = 1;

    return (
        <div className="grid items-start gap-4 lg:grid-cols-[13rem_minmax(0,1fr)_20rem]">
            <aside className="flex flex-col gap-4 lg:sticky lg:top-20">
                {palette.map(([heading, types]) => (
                    <div key={heading} className="flex flex-col gap-1.5">
                        <p className="text-[11px] font-semibold tracking-wider text-zinc-500 uppercase">{heading}</p>
                        <div className="grid grid-cols-2 gap-1.5 lg:grid-cols-1">
                            {types.map(([type, label, icon]) => (
                                <button
                                    key={type}
                                    type="button"
                                    draggable
                                    title={`Drag onto the form, or click to add ${label.toLowerCase()} at the end`}
                                    onDragStart={(event) => {
                                        event.dataTransfer.setData(DRAG_TYPE, type);
                                        event.dataTransfer.effectAllowed = 'copy';
                                    }}
                                    onDragEnd={() => setDropAt(null)}
                                    onClick={() => insert(type, fields.length)}
                                    className="flex cursor-grab items-center gap-2 rounded-lg border border-zinc-200 bg-white px-2.5 py-1.5 text-left text-sm text-zinc-700 shadow-xs transition hover:border-emerald-500 hover:text-emerald-800 active:cursor-grabbing"
                                >
                                    <svg
                                        viewBox="0 0 20 20"
                                        className="size-4 shrink-0 text-zinc-400"
                                        fill="none"
                                        stroke="currentColor"
                                        strokeWidth="1.5"
                                        strokeLinecap="round"
                                        strokeLinejoin="round"
                                        aria-hidden="true"
                                    >
                                        <path d={icon} />
                                    </svg>
                                    {label}
                                </button>
                            ))}
                        </div>
                    </div>
                ))}
            </aside>

            <div
                className="flex min-h-80 flex-col rounded-xl border border-zinc-200 bg-white p-3 shadow-xs"
                onDragOver={(event) => {
                    event.preventDefault();
                    if (fields.length === 0) {
                        setDropAt(0);
                    }
                }}
                onDragLeave={(event) => {
                    if (!event.currentTarget.contains(event.relatedTarget as Node)) {
                        setDropAt(null);
                    }
                }}
                onDrop={(event) => drop(event, dropAt ?? fields.length)}
            >
                {fields.length === 0 && (
                    <div
                        className={`flex flex-1 flex-col items-center justify-center gap-1 rounded-lg border-2 border-dashed p-10 text-center text-sm ${dropAt === 0 ? 'border-emerald-500 bg-emerald-50 text-emerald-800' : 'border-zinc-200 text-zinc-500'}`}
                    >
                        <span className="font-medium">Drag fields here</span>
                        <span>or click a field type on the left to add it.</span>
                    </div>
                )}
                {fields.map((field, index) => {
                    if (field.type === 'page' && index > 0) {
                        page += 1;
                    }

                    return (
                        <div key={field.id} onDragOver={(event) => over(event, index)}>
                            {dropAt === index && <DropLine />}
                            <FieldCard
                                field={field}
                                index={index}
                                page={page}
                                selected={field.id === selected}
                                onSelect={() => setSelected(field.id)}
                                onDuplicate={() => {
                                    const copy = {
                                        ...structuredClone(field),
                                        id: freshId(),
                                        name: field.name ? uniqueName(`${field.name}_copy`, fields) : '',
                                    };
                                    const next = [...fields];
                                    next.splice(index + 1, 0, copy);
                                    onChange(next);
                                    setSelected(copy.id);
                                }}
                                onRemove={async () => {
                                    const used = fields.some((other) =>
                                        other.conditions?.rules.some((rule) => rule.field === field.name),
                                    );

                                    if (
                                        !used ||
                                        (await confirmAction({
                                            title: `Remove ${field.label || 'this field'}?`,
                                            message:
                                                'Other fields show or hide based on it. Their rules will need changing.',
                                            confirmLabel: 'Remove field',
                                            danger: true,
                                        }))
                                    ) {
                                        onChange(fields.filter((other) => other.id !== field.id));
                                    }
                                }}
                                onMove={(to) => onChange(moved(fields, index, to))}
                                count={fields.length}
                            />
                            {index === fields.length - 1 && dropAt === fields.length && <DropLine />}
                        </div>
                    );
                })}
            </div>

            <aside className="lg:sticky lg:top-20">
                {current ? (
                    <FieldSettings key={current.id} field={current} fields={fields} onChange={replace} />
                ) : (
                    <Card>
                        <p className="text-sm text-zinc-500">Select a field to change its settings.</p>
                    </Card>
                )}
            </aside>
        </div>
    );
}

function DropLine() {
    return <div className="my-1 h-1 rounded-full bg-emerald-500" aria-hidden="true" />;
}

function FieldCard({
    field,
    index,
    page,
    selected,
    count,
    onSelect,
    onDuplicate,
    onRemove,
    onMove,
}: {
    field: FormField;
    index: number;
    page: number;
    selected: boolean;
    count: number;
    onSelect: () => void;
    onDuplicate: () => void;
    onRemove: () => void;
    onMove: (to: number) => void;
}) {
    const tools = (
        <div
            className="absolute top-1.5 right-1.5 flex gap-0.5 rounded-lg bg-white/90 opacity-0 transition group-hover:opacity-100 group-focus-within:opacity-100 data-[selected=true]:opacity-100"
            data-selected={selected}
        >
            <Button
                variant="ghost"
                className="px-2 py-1"
                aria-label="Move up"
                disabled={index === 0}
                onClick={() => onMove(index - 1)}
            >
                ↑
            </Button>
            <Button
                variant="ghost"
                className="px-2 py-1"
                aria-label="Move down"
                disabled={index === count - 1}
                onClick={() => onMove(index + 1)}
            >
                ↓
            </Button>
            <Button variant="ghost" className="px-2 py-1" aria-label="Duplicate" onClick={onDuplicate}>
                ⧉
            </Button>
            <Button variant="ghost" className="px-2 py-1 text-red-700" aria-label="Remove" onClick={onRemove}>
                ✕
            </Button>
        </div>
    );

    const shell = (children: ReactNode) => (
        <div
            role="button"
            tabIndex={0}
            draggable
            onDragStart={(event) => {
                event.dataTransfer.setData(DRAG_INDEX, String(index));
                event.dataTransfer.effectAllowed = 'move';
            }}
            onClick={onSelect}
            onKeyDown={(event) => event.key === 'Enter' && event.target === event.currentTarget && onSelect()}
            className={`group relative flex cursor-grab items-start gap-2 rounded-lg border px-3 py-2.5 outline-none transition active:cursor-grabbing ${selected ? 'border-emerald-500 bg-emerald-50/40 ring-3 ring-emerald-600/10' : 'border-transparent hover:border-zinc-300 hover:bg-zinc-50'}`}
        >
            <span className="mt-0.5 text-zinc-300 select-none" aria-hidden="true">
                ⋮⋮
            </span>
            <div className="min-w-0 flex-1">{children}</div>
            {tools}
        </div>
    );

    if (field.type === 'page') {
        return shell(
            <div className="flex items-center gap-3 py-1">
                <span className="h-px flex-1 border-t-2 border-dashed border-zinc-300" />
                <span className="text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                    Page {page}
                    {field.label ? `: ${field.label}` : ''}
                    {field.conditions && ' (conditional)'}
                </span>
                <span className="h-px flex-1 border-t-2 border-dashed border-zinc-300" />
            </div>,
        );
    }

    if (field.type === 'section') {
        return shell(
            <div className="border-b border-zinc-200 pb-1">
                <p className="text-base font-semibold text-zinc-900">{field.label || 'Section'}</p>
                {field.description && <p className="text-sm text-zinc-500">{field.description}</p>}
            </div>,
        );
    }

    if (field.type === 'html') {
        return shell(
            <div className="rounded-md bg-zinc-50 p-2 font-mono text-xs text-zinc-500">
                {(field.content ?? '').slice(0, 160) || 'HTML'}
            </div>,
        );
    }

    return shell(
        <div className="flex flex-col gap-1.5">
            <div className="flex flex-wrap items-center gap-2">
                <span className="text-sm font-medium text-zinc-900">
                    {field.label || '(no label)'}
                    {field.required && <span className="text-red-600"> *</span>}
                </span>
                <Badge>{typeNames[field.type] ?? field.type}</Badge>
                {field.conditions && <Badge tone="amber">conditional</Badge>}
                {field.width && field.width !== 'full' && <Badge>{field.width}</Badge>}
            </div>
            <MockControl field={field} />
            {field.description && <p className="text-xs text-zinc-500">{field.description}</p>}
        </div>,
    );
}

function MockControl({ field }: { field: FormField }) {
    const box = 'rounded-md border border-zinc-200 bg-white px-2.5 py-1.5 text-sm text-zinc-400';

    switch (field.type) {
        case 'textarea':
            return <div className={`${box} h-14`}>{field.placeholder}</div>;
        case 'radio':
        case 'checkbox':
            return (
                <div className="flex flex-col gap-1">
                    {(field.choices ?? []).slice(0, 4).map((choice) => (
                        <span key={choice.value} className="flex items-center gap-2 text-sm text-zinc-600">
                            <span
                                className={`size-3.5 border border-zinc-300 ${field.type === 'radio' ? 'rounded-full' : 'rounded-sm'}`}
                            />
                            {choice.label}
                        </span>
                    ))}
                    {(field.choices ?? []).length > 4 && <span className="text-xs text-zinc-400">and more…</span>}
                </div>
            );
        case 'select':
            return (
                <div className={`${box} flex justify-between`}>
                    <span>{field.placeholder || field.choices?.[0]?.label || 'Choose…'}</span>
                    <span>▾</span>
                </div>
            );
        case 'name':
            return (
                <div className="grid grid-cols-2 gap-2">
                    <div className={box}>First</div>
                    <div className={box}>Last</div>
                </div>
            );
        case 'address':
            return (
                <div className="grid grid-cols-2 gap-2">
                    <div className={`${box} col-span-2`}>Street address</div>
                    <div className={box}>City</div>
                    <div className={box}>Postcode</div>
                </div>
            );
        case 'consent':
            return (
                <span className="flex items-center gap-2 text-sm text-zinc-600">
                    <span className="size-3.5 rounded-sm border border-zinc-300" />
                    {field.description || 'Ticked to agree'}
                </span>
            );
        case 'file':
            return (
                <div className={`${box} border-dashed text-center`}>
                    Drop {field.multiple ? 'files' : 'a file'} or browse
                    {field.allowed_extensions?.length ? ` (${field.allowed_extensions.join(', ')})` : ''}
                </div>
            );
        case 'hidden':
            return <p className="text-xs text-zinc-400 italic">Not shown to visitors.</p>;
        default:
            return <div className={box}>{field.placeholder || '\u00a0'}</div>;
    }
}

function FieldSettings({
    field,
    fields,
    onChange,
}: {
    field: FormField;
    fields: FormField[];
    onChange: (field: FormField) => void;
}) {
    const [section, setSection] = useState<'general' | 'advanced' | 'logic'>('general');
    const set = (patch: Partial<FormField>) => onChange({ ...field, ...patch });
    const holdsValue = !layoutTypes.includes(field.type);
    const others = fields.filter((other) => other.id !== field.id);
    const number = (value: string) => (value === '' ? null : Number(value));

    return (
        <Card title={`${typeNames[field.type] ?? field.type} field`}>
            <div className="-mt-1 flex gap-1 rounded-lg bg-zinc-100 p-1 text-sm">
                {(['general', 'advanced', 'logic'] as const)
                    .filter((value) => value !== 'advanced' || holdsValue)
                    .map((value) => (
                        <button
                            key={value}
                            type="button"
                            className={`flex-1 cursor-pointer rounded-md px-2 py-1 capitalize transition ${section === value ? 'bg-white font-medium text-zinc-900 shadow-xs' : 'text-zinc-500 hover:text-zinc-800'}`}
                            onClick={() => setSection(value)}
                        >
                            {value}
                        </button>
                    ))}
            </div>

            {section === 'general' && (
                <>
                    {field.type !== 'html' && (
                        <Labeled label={field.type === 'page' ? 'Page title' : 'Label'}>
                            <Input
                                value={field.label}
                                onChange={(event) => {
                                    const label = event.target.value;
                                    const followsLabel =
                                        holdsValue &&
                                        (!field.name || field.name === uniqueName(nameFrom(field.label), others));
                                    set({
                                        label,
                                        name: followsLabel ? uniqueName(nameFrom(label), others) : field.name,
                                    });
                                }}
                            />
                        </Labeled>
                    )}
                    {field.type === 'html' && (
                        <Labeled label="Content" hint="HTML is passed to the frontend as written.">
                            <Textarea
                                rows={8}
                                className="font-mono"
                                value={field.content ?? ''}
                                onChange={(event) => set({ content: event.target.value })}
                            />
                        </Labeled>
                    )}
                    {field.type !== 'page' && field.type !== 'html' && (
                        <Labeled label="Description" hint="Help text shown with the field.">
                            <Textarea
                                rows={2}
                                value={field.description ?? ''}
                                onChange={(event) => set({ description: event.target.value })}
                            />
                        </Labeled>
                    )}
                    {choiceTypes.includes(field.type) && (
                        <ChoicesEditor field={field} onChange={(choices) => set({ choices })} />
                    )}
                    {field.type === 'page' && (
                        <div className="grid grid-cols-2 gap-3">
                            <Labeled label="Next button">
                                <Input
                                    value={field.next_label ?? ''}
                                    placeholder="Next"
                                    onChange={(event) => set({ next_label: event.target.value })}
                                />
                            </Labeled>
                            <Labeled label="Back button">
                                <Input
                                    value={field.previous_label ?? ''}
                                    placeholder="Back"
                                    onChange={(event) => set({ previous_label: event.target.value })}
                                />
                            </Labeled>
                        </div>
                    )}
                    {textTypes.includes(field.type) && field.type !== 'select' && (
                        <Labeled label="Placeholder">
                            <Input
                                value={field.placeholder ?? ''}
                                onChange={(event) => set({ placeholder: event.target.value })}
                            />
                        </Labeled>
                    )}
                    {field.type === 'number' && (
                        <div className="grid grid-cols-2 gap-3">
                            <Labeled label="Smallest">
                                <Input
                                    type="number"
                                    value={field.min ?? ''}
                                    onChange={(event) => set({ min: number(event.target.value) })}
                                />
                            </Labeled>
                            <Labeled label="Largest">
                                <Input
                                    type="number"
                                    value={field.max ?? ''}
                                    onChange={(event) => set({ max: number(event.target.value) })}
                                />
                            </Labeled>
                        </div>
                    )}
                    {field.type === 'file' && (
                        <>
                            <Labeled
                                label="Allowed file types"
                                hint="Comma-separated, such as pdf, docx, jpg. Empty takes common documents and images."
                            >
                                <Input
                                    value={(field.allowed_extensions ?? []).join(', ')}
                                    onChange={(event) =>
                                        set({
                                            allowed_extensions: event.target.value
                                                .split(',')
                                                .map((extension) => extension.trim())
                                                .filter(Boolean),
                                        })
                                    }
                                />
                            </Labeled>
                            <div className="grid grid-cols-2 gap-3">
                                <Labeled label="Largest file (MB)">
                                    <Input
                                        type="number"
                                        min="0"
                                        step="0.5"
                                        placeholder="10"
                                        value={field.max_file_size ?? ''}
                                        onChange={(event) => set({ max_file_size: number(event.target.value) })}
                                    />
                                </Labeled>
                                {field.multiple && (
                                    <Labeled label="Most files">
                                        <Input
                                            type="number"
                                            min="1"
                                            placeholder="10"
                                            value={field.max_files ?? ''}
                                            onChange={(event) => set({ max_files: number(event.target.value) })}
                                        />
                                    </Labeled>
                                )}
                            </div>
                        </>
                    )}
                    {(field.type === 'select' || field.type === 'file') && (
                        <Checkbox
                            label={field.type === 'file' ? 'Take several files' : 'Let visitors choose several'}
                            checked={Boolean(field.multiple)}
                            onChange={(multiple) => set({ multiple })}
                        />
                    )}
                    {holdsValue && field.type !== 'hidden' && (
                        <Checkbox
                            label="Required"
                            checked={Boolean(field.required)}
                            onChange={(required) => set({ required })}
                        />
                    )}
                    {field.type === 'hidden' && (
                        <Labeled label="Value" hint="Sent with every submission unless the frontend fills it in.">
                            <Input
                                value={field.default_value ?? ''}
                                onChange={(event) => set({ default_value: event.target.value })}
                            />
                        </Labeled>
                    )}
                </>
            )}

            {section === 'advanced' && holdsValue && (
                <>
                    <Labeled
                        label="Field name"
                        hint="The key the value is submitted and stored under, and its merge tag."
                    >
                        <Input value={field.name} onChange={(event) => set({ name: nameFrom(event.target.value) })} />
                    </Labeled>
                    <p className="-mt-2 text-xs text-zinc-500">
                        Merge tag: <code>{`{${field.name}}`}</code>
                    </p>
                    {field.required && (
                        <Labeled label="Message when left empty">
                            <Input
                                value={field.error_message ?? ''}
                                placeholder={`The ${field.label || field.name} field is required.`}
                                onChange={(event) => set({ error_message: event.target.value })}
                            />
                        </Labeled>
                    )}
                    {['text', 'textarea', 'hidden'].includes(field.type) && (
                        <>
                            <Labeled label="Longest answer (characters)">
                                <Input
                                    type="number"
                                    min="1"
                                    value={field.max_length ?? ''}
                                    onChange={(event) => set({ max_length: number(event.target.value) })}
                                />
                            </Labeled>
                            <Labeled
                                label="Pattern"
                                hint="A regular expression the whole answer must match, such as [A-Z]{2}[0-9]{4}."
                            >
                                <Input
                                    className="font-mono"
                                    value={field.pattern ?? ''}
                                    onChange={(event) => set({ pattern: event.target.value })}
                                />
                            </Labeled>
                            {field.pattern && (
                                <Labeled label="Message when it doesn't match">
                                    <Input
                                        value={field.pattern_message ?? ''}
                                        onChange={(event) => set({ pattern_message: event.target.value })}
                                    />
                                </Labeled>
                            )}
                        </>
                    )}
                    {field.type === 'checkbox' && (
                        <div className="grid grid-cols-2 gap-3">
                            <Labeled label="Fewest choices">
                                <Input
                                    type="number"
                                    min="0"
                                    value={field.min ?? ''}
                                    onChange={(event) => set({ min: number(event.target.value) })}
                                />
                            </Labeled>
                            <Labeled label="Most choices">
                                <Input
                                    type="number"
                                    min="0"
                                    value={field.max ?? ''}
                                    onChange={(event) => set({ max: number(event.target.value) })}
                                />
                            </Labeled>
                        </div>
                    )}
                    {!['hidden', 'textarea', 'select', 'radio', 'checkbox', 'consent', 'file', 'hidden'].includes(
                        field.type,
                    ) && (
                        <Labeled label="Default value">
                            <Input
                                value={typeof field.default_value === 'string' ? field.default_value : ''}
                                onChange={(event) => set({ default_value: event.target.value })}
                            />
                        </Labeled>
                    )}
                    <div className="grid grid-cols-2 gap-3">
                        <Labeled label="Width">
                            <Select value={field.width ?? 'full'} onChange={(width) => set({ width })}>
                                <option value="full">Full</option>
                                <option value="half">Half</option>
                                <option value="third">Third</option>
                            </Select>
                        </Labeled>
                        <Labeled label="CSS class">
                            <Input
                                value={field.css_class ?? ''}
                                onChange={(event) => set({ css_class: event.target.value })}
                            />
                        </Labeled>
                    </div>
                </>
            )}

            {section === 'logic' && (
                <LogicEditor
                    subject={field.type === 'page' ? 'page' : 'field'}
                    logic={field.conditions}
                    fields={fields.slice(
                        0,
                        fields.findIndex((other) => other.id === field.id),
                    )}
                    onChange={(conditions) => set({ conditions })}
                />
            )}
        </Card>
    );
}

function ChoicesEditor({ field, onChange }: { field: FormField; onChange: (choices: FormField['choices']) => void }) {
    const choices = field.choices ?? [];
    const [values, setValues] = useState(() => choices.some((choice) => choice.value !== choice.label));
    const replace = (index: number, patch: Partial<{ value: string; label: string }>) =>
        onChange(
            choices.map((choice, at) => {
                if (at !== index) {
                    return choice;
                }
                const next = { ...choice, ...patch };

                return values || patch.value !== undefined ? next : { ...next, value: next.label };
            }),
        );

    return (
        <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between">
                <span className="text-sm font-medium text-zinc-800">Choices</span>
                <Checkbox label="Separate values" checked={values} onChange={setValues} />
            </div>
            {choices.map((choice, index) => (
                <div key={index} className="flex items-center gap-1">
                    <Input
                        aria-label="Choice label"
                        value={choice.label}
                        onChange={(event) => replace(index, { label: event.target.value })}
                    />
                    {values && (
                        <Input
                            aria-label="Choice value"
                            className="font-mono"
                            value={choice.value}
                            onChange={(event) => replace(index, { value: event.target.value })}
                        />
                    )}
                    <Button
                        variant="ghost"
                        className="px-2"
                        aria-label="Move choice up"
                        disabled={index === 0}
                        onClick={() => onChange(moved(choices, index, index - 1))}
                    >
                        ↑
                    </Button>
                    <Button
                        variant="ghost"
                        className="px-2"
                        aria-label="Remove choice"
                        onClick={() => onChange(choices.filter((_, at) => at !== index))}
                    >
                        ✕
                    </Button>
                </div>
            ))}
            <div className="flex gap-2">
                <Button
                    onClick={() => {
                        const label = `Choice ${choices.length + 1}`;
                        onChange([...choices, { value: label, label }]);
                    }}
                >
                    + Add choice
                </Button>
                <Button
                    variant="ghost"
                    onClick={async () => {
                        const pasted = await askFor({
                            title: 'Add several choices',
                            label: 'One per line, or separated by commas',
                            confirmLabel: 'Add choices',
                        });
                        if (pasted) {
                            const added = pasted
                                .split(/[\n,]/)
                                .map((line) => line.trim())
                                .filter(Boolean)
                                .map((label) => ({ value: label, label }));
                            onChange([...choices, ...added]);
                        }
                    }}
                >
                    Bulk add
                </Button>
            </div>
        </div>
    );
}

/* ---------------------------------------------------------------- Settings */

function FormSettings({
    form,
    set,
    setSettings,
}: {
    form: Json;
    set: (patch: Json) => void;
    setSettings: (patch: Json) => void;
}) {
    const settings = form.settings;

    return (
        <div className="grid gap-4 lg:grid-cols-2">
            <Card title="Form">
                <Labeled label="Title" required>
                    <Input value={form.title} onChange={(event) => set({ title: event.target.value })} />
                </Labeled>
                <Labeled
                    label="Slug"
                    hint="Part of the form's API address. Changing it breaks frontends that use the old one."
                >
                    <Input value={form.slug} onChange={(event) => set({ slug: event.target.value })} />
                </Labeled>
                <Labeled label="Description" hint="Shown above the form, if the frontend shows it.">
                    <Textarea
                        rows={3}
                        value={form.description ?? ''}
                        onChange={(event) => set({ description: event.target.value })}
                    />
                </Labeled>
                <Labeled label="Submit button">
                    <Input
                        value={settings.submit_label}
                        onChange={(event) => setSettings({ submit_label: event.target.value })}
                    />
                </Labeled>
                <Checkbox label="Taking submissions" checked={form.active} onChange={(active) => set({ active })} />
            </Card>
            <div className="flex flex-col gap-4">
                <Card title="Entries">
                    <Checkbox
                        label="Keep entries in the admin"
                        checked={settings.store_entries}
                        onChange={(store_entries) => setSettings({ store_entries })}
                    />
                    <Checkbox
                        label="Keep each visitor's IP address and browser"
                        checked={settings.save_ip}
                        onChange={(save_ip) => setSettings({ save_ip })}
                    />
                    <div className="grid gap-3 sm:grid-cols-2">
                        <Labeled label="Close after this many entries" hint="Empty for no limit.">
                            <Input
                                type="number"
                                min="1"
                                value={settings.limit_entries ?? ''}
                                onChange={(event) =>
                                    setSettings({
                                        limit_entries: event.target.value === '' ? null : Number(event.target.value),
                                    })
                                }
                            />
                        </Labeled>
                    </div>
                    <Labeled label="Message once closed">
                        <Input
                            value={settings.closed_message}
                            onChange={(event) => setSettings({ closed_message: event.target.value })}
                        />
                    </Labeled>
                </Card>
                <Card title="Spam protection">
                    <Checkbox
                        label="Hidden trap field (honeypot)"
                        checked={settings.honeypot}
                        onChange={(honeypot) => setSettings({ honeypot })}
                    />
                    <Labeled
                        label="Fastest a person can fill it in (seconds)"
                        hint="Submissions sent sooner after the form loads are kept as spam. 0 turns this off. Frontends send back the token from the form's definition."
                    >
                        <Input
                            type="number"
                            min="0"
                            value={settings.min_seconds}
                            onChange={(event) => setSettings({ min_seconds: Number(event.target.value || 0) })}
                        />
                    </Labeled>
                    <p className="text-xs text-zinc-500">
                        Each visitor can send up to 10 submissions a minute. Spam is kept under the entries' Spam tab,
                        and sends no emails.
                    </p>
                </Card>
            </div>
        </div>
    );
}

function MergeTags({ fields }: { fields: FormField[] }) {
    const tags = [
        ...fields.filter((field) => field.name).map((field) => field.name),
        'all_fields',
        'form_title',
        'entry_id',
        'entry_url',
        'source_url',
        'date',
    ];

    return (
        <p className="flex flex-wrap gap-1 text-xs text-zinc-500">
            <span>Merge tags:</span>
            {tags.map((tag) => (
                <code key={tag} className="rounded bg-zinc-100 px-1">{`{${tag}}`}</code>
            ))}
        </p>
    );
}

function Confirmations({
    confirmations,
    fields,
    onChange,
}: {
    confirmations: Json[];
    fields: FormField[];
    onChange: (confirmations: Json[]) => void;
}) {
    const replace = (index: number, patch: Json) =>
        onChange(
            confirmations.map((confirmation, at) => (at === index ? { ...confirmation, ...patch } : confirmation)),
        );

    return (
        <div className="flex flex-col gap-4">
            <p className="text-sm text-zinc-600">
                After a submission the frontend shows the first confirmation whose conditions match, or the first one
                without conditions.
            </p>
            {confirmations.map((confirmation, index) => (
                <Card
                    key={confirmation.id || index}
                    title={confirmation.name || 'Confirmation'}
                    actions={
                        confirmations.length > 1 && (
                            <Button
                                variant="ghost"
                                className="text-red-700"
                                onClick={() => onChange(confirmations.filter((_, at) => at !== index))}
                            >
                                Remove
                            </Button>
                        )
                    }
                >
                    <div className="grid gap-3 sm:grid-cols-2">
                        <Labeled label="Name">
                            <Input
                                value={confirmation.name}
                                onChange={(event) => replace(index, { name: event.target.value })}
                            />
                        </Labeled>
                        <Labeled label="Type">
                            <Select value={confirmation.type} onChange={(type) => replace(index, { type })}>
                                <option value="message">Show a message</option>
                                <option value="redirect">Go to a page</option>
                            </Select>
                        </Labeled>
                    </div>
                    {confirmation.type === 'redirect' ? (
                        <Labeled
                            label="Address"
                            hint="A path such as /thank-you, or a full URL. Merge tags in the query string are filled in."
                        >
                            <Input
                                value={confirmation.url}
                                onChange={(event) => replace(index, { url: event.target.value })}
                            />
                        </Labeled>
                    ) : (
                        <Labeled label="Message">
                            <Textarea
                                rows={4}
                                value={confirmation.message}
                                onChange={(event) => replace(index, { message: event.target.value })}
                            />
                        </Labeled>
                    )}
                    <MergeTags fields={fields} />
                    <LogicEditor
                        subject="confirmation"
                        logic={confirmation.conditions}
                        fields={fields}
                        onChange={(conditions) => replace(index, { conditions })}
                    />
                </Card>
            ))}
            <div>
                <Button
                    onClick={() =>
                        onChange([
                            ...confirmations,
                            {
                                id: '',
                                name: 'New confirmation',
                                type: 'message',
                                message: 'Thanks!',
                                url: '',
                                conditions: null,
                            },
                        ])
                    }
                >
                    + Add confirmation
                </Button>
            </div>
        </div>
    );
}

function Notifications({
    notifications,
    fields,
    onChange,
}: {
    notifications: Json[];
    fields: FormField[];
    onChange: (notifications: Json[]) => void;
}) {
    const replace = (index: number, patch: Json) =>
        onChange(
            notifications.map((notification, at) => (at === index ? { ...notification, ...patch } : notification)),
        );
    const emails = fields.filter((field) => field.type === 'email' && field.name);

    return (
        <div className="flex flex-col gap-4">
            <p className="text-sm text-zinc-600">
                Emails sent when someone submits the form. They go through the site's mail settings (
                <code className="text-xs">MAIL_MAILER</code>).
            </p>
            {notifications.length === 0 && (
                <Card>
                    <p className="text-sm text-zinc-500">This form sends no emails.</p>
                </Card>
            )}
            {notifications.map((notification, index) => (
                <Card
                    key={notification.id || index}
                    title={
                        <span className="flex items-center gap-2">
                            {notification.name || 'Notification'}
                            {!notification.active && <Badge>Off</Badge>}
                        </span>
                    }
                    actions={
                        <Button
                            variant="ghost"
                            className="text-red-700"
                            onClick={() => onChange(notifications.filter((_, at) => at !== index))}
                        >
                            Remove
                        </Button>
                    }
                >
                    <div className="grid gap-3 sm:grid-cols-2">
                        <Labeled label="Name">
                            <Input
                                value={notification.name}
                                onChange={(event) => replace(index, { name: event.target.value })}
                            />
                        </Labeled>
                        <Labeled
                            label="Send to"
                            hint={
                                emails.length
                                    ? `Use {${emails[0].name}} to email the visitor.`
                                    : 'Comma-separated addresses.'
                            }
                        >
                            <Input
                                value={notification.to}
                                onChange={(event) => replace(index, { to: event.target.value })}
                            />
                        </Labeled>
                        <Labeled label="Cc">
                            <Input
                                value={notification.cc}
                                onChange={(event) => replace(index, { cc: event.target.value })}
                            />
                        </Labeled>
                        <Labeled label="Bcc">
                            <Input
                                value={notification.bcc}
                                onChange={(event) => replace(index, { bcc: event.target.value })}
                            />
                        </Labeled>
                        <Labeled label="Reply to">
                            <Input
                                value={notification.reply_to}
                                placeholder={emails.length ? `{${emails[0].name}}` : ''}
                                onChange={(event) => replace(index, { reply_to: event.target.value })}
                            />
                        </Labeled>
                        <Labeled label="From name">
                            <Input
                                value={notification.from_name}
                                onChange={(event) => replace(index, { from_name: event.target.value })}
                            />
                        </Labeled>
                    </div>
                    <Labeled label="Subject">
                        <Input
                            value={notification.subject}
                            onChange={(event) => replace(index, { subject: event.target.value })}
                        />
                    </Labeled>
                    <Labeled label="Message">
                        <Textarea
                            rows={5}
                            value={notification.message}
                            onChange={(event) => replace(index, { message: event.target.value })}
                        />
                    </Labeled>
                    <MergeTags fields={fields} />
                    <Checkbox
                        label="Send this notification"
                        checked={notification.active}
                        onChange={(active) => replace(index, { active })}
                    />
                    <LogicEditor
                        subject="notification"
                        logic={notification.conditions}
                        fields={fields}
                        onChange={(conditions) => replace(index, { conditions })}
                    />
                </Card>
            ))}
            <div>
                <Button
                    onClick={() =>
                        onChange([
                            ...notifications,
                            {
                                id: '',
                                name: 'New notification',
                                active: true,
                                to: emails.length ? `{${emails[0].name}}` : '',
                                cc: '',
                                bcc: '',
                                reply_to: '',
                                from_name: '',
                                subject: 'Thanks for getting in touch',
                                message: '{all_fields}',
                                conditions: null,
                            },
                        ])
                    }
                >
                    + Add notification
                </Button>
            </div>
        </div>
    );
}

/* ---------------------------------------------------------------- Preview */

function FormPreview({ form }: { form: Json }) {
    const fields: FormField[] = form.fields;
    const [values, setValues] = useState<Record<string, Json>>({});
    const [page, setPage] = useState(0);
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [done, setDone] = useState(false);
    const shown = visibility(fields, values);

    const pages: FormField[][] = [[]];
    fields.forEach((field, index) => {
        if (field.type === 'page' && index > 0) {
            pages.push([]);
        }
        pages[pages.length - 1].push(field);
    });
    const visiblePages = pages
        .map((fieldsOnPage, number) => ({ fieldsOnPage, number }))
        .filter(({ fieldsOnPage }) => fieldsOnPage[0]?.type !== 'page' || shown[fieldsOnPage[0].id]);
    const at = Math.min(page, visiblePages.length - 1);
    const current = visiblePages[at]?.fieldsOnPage ?? [];

    const check = () => {
        const found: Record<string, string> = {};
        for (const field of current) {
            if (field.required && shown[field.id] && textsOf(values[field.name]).length === 0) {
                found[field.name] = field.error_message || `The ${field.label || field.name} field is required.`;
            }
        }
        setErrors(found);

        return Object.keys(found).length === 0;
    };

    const confirmation = (form.settings.confirmations ?? []).find(
        (candidate: Json) => !candidate.conditions || logicAllows(candidate.conditions, values),
    );

    if (done) {
        return (
            <Card>
                {confirmation?.type === 'redirect' ? (
                    <p className="text-sm text-zinc-700">
                        The visitor would be sent to <code>{confirmation.url}</code>.
                    </p>
                ) : (
                    <p className="text-sm whitespace-pre-line text-zinc-700">{confirmation?.message}</p>
                )}
                <div>
                    <Button
                        onClick={() => {
                            setDone(false);
                            setValues({});
                            setPage(0);
                        }}
                    >
                        Start again
                    </Button>
                </div>
            </Card>
        );
    }

    const pageField = current[0]?.type === 'page' ? current[0] : null;

    return (
        <Card
            title={
                <span className="flex items-center gap-2">
                    {form.title}
                    {visiblePages.length > 1 && (
                        <Badge>
                            Page {at + 1} of {visiblePages.length}
                        </Badge>
                    )}
                </span>
            }
        >
            <p className="-mt-1 text-xs text-zinc-500">
                A working preview with conditional logic and pages. Nothing is sent. Your frontend draws the real form
                with its own styles.
            </p>
            {pageField?.label && <h3 className="text-base font-semibold">{pageField.label}</h3>}
            <div className="grid grid-cols-6 gap-4">
                {current
                    .filter((field) => field.type !== 'page' && field.type !== 'hidden' && shown[field.id])
                    .map((field) => (
                        <div
                            key={field.id}
                            className={
                                field.width === 'half'
                                    ? 'col-span-6 sm:col-span-3'
                                    : field.width === 'third'
                                      ? 'col-span-6 sm:col-span-2'
                                      : 'col-span-6'
                            }
                        >
                            <PreviewField
                                field={field}
                                value={values[field.name]}
                                error={errors[field.name]}
                                onChange={(value) => setValues({ ...values, [field.name]: value })}
                            />
                        </div>
                    ))}
            </div>
            <div className="flex justify-between gap-2">
                {at > 0 ? (
                    <Button onClick={() => setPage(at - 1)}>{pageField?.previous_label || 'Back'}</Button>
                ) : (
                    <span />
                )}
                {at < visiblePages.length - 1 ? (
                    <Button variant="primary" onClick={() => check() && setPage(at + 1)}>
                        {visiblePages[at + 1]?.fieldsOnPage[0]?.next_label || 'Next'}
                    </Button>
                ) : (
                    <Button variant="primary" onClick={() => check() && setDone(true)}>
                        {form.settings.submit_label || 'Submit'}
                    </Button>
                )}
            </div>
        </Card>
    );
}

function PreviewField({
    field,
    value,
    error,
    onChange,
}: {
    field: FormField;
    value: Json;
    error?: string;
    onChange: (value: Json) => void;
}) {
    if (field.type === 'section') {
        return (
            <div className="border-b border-zinc-200 pb-1">
                <h3 className="text-base font-semibold">{field.label}</h3>
                {field.description && <p className="text-sm text-zinc-500">{field.description}</p>}
            </div>
        );
    }

    if (field.type === 'html') {
        return (
            <div
                className="prose prose-sm text-sm text-zinc-700"
                dangerouslySetInnerHTML={{ __html: field.content ?? '' }}
            />
        );
    }

    const parts = (names: [string, string][]) => (
        <div className="grid gap-2 sm:grid-cols-2">
            {names.map(([name, label]) => (
                <Input
                    key={name}
                    aria-label={label}
                    placeholder={label}
                    value={value?.[name] ?? ''}
                    onChange={(event) => onChange({ ...value, [name]: event.target.value })}
                />
            ))}
        </div>
    );

    let control: ReactNode;
    switch (field.type) {
        case 'textarea':
            control = (
                <Textarea
                    value={value ?? ''}
                    placeholder={field.placeholder}
                    onChange={(event) => onChange(event.target.value)}
                />
            );
            break;
        case 'select':
            control = (
                <Select value={value ?? ''} placeholder={field.placeholder || 'Choose…'} onChange={onChange}>
                    {(field.choices ?? []).map((choice) => (
                        <option key={choice.value} value={choice.value}>
                            {choice.label}
                        </option>
                    ))}
                </Select>
            );
            break;
        case 'radio':
        case 'checkbox':
            control = (
                <div className="flex flex-col gap-1.5">
                    {(field.choices ?? []).map((choice) => {
                        const chosen: string[] = Array.isArray(value) ? value : [];

                        return (
                            <label key={choice.value} className="flex items-center gap-2 text-sm">
                                <input
                                    type={field.type}
                                    className="accent-emerald-700"
                                    checked={
                                        field.type === 'radio' ? value === choice.value : chosen.includes(choice.value)
                                    }
                                    onChange={(event) =>
                                        onChange(
                                            field.type === 'radio'
                                                ? choice.value
                                                : event.target.checked
                                                  ? [...chosen, choice.value]
                                                  : chosen.filter((item) => item !== choice.value),
                                        )
                                    }
                                />
                                {choice.label}
                            </label>
                        );
                    })}
                </div>
            );
            break;
        case 'consent':
            return (
                <div className="flex flex-col gap-1">
                    <Checkbox label={field.label} checked={Boolean(value)} onChange={onChange} />
                    {field.description && <p className="text-xs text-zinc-500">{field.description}</p>}
                    {error && <p className="text-xs text-red-700">{error}</p>}
                </div>
            );
        case 'name':
            control = parts([
                ['first', 'First name'],
                ['last', 'Last name'],
            ]);
            break;
        case 'address':
            control = parts([
                ['street', 'Street address'],
                ['street2', 'Address line 2'],
                ['city', 'City'],
                ['region', 'Region'],
                ['postcode', 'Postcode'],
                ['country', 'Country'],
            ]);
            break;
        case 'file':
            control = (
                <input
                    type="file"
                    multiple={field.multiple}
                    className="text-sm"
                    accept={(field.allowed_extensions ?? []).map((extension) => `.${extension}`).join(',') || undefined}
                    onChange={(event) => onChange(Array.from(event.target.files ?? []).map((file) => file.name))}
                />
            );
            break;
        default:
            control = (
                <Input
                    type={
                        { email: 'email', phone: 'tel', number: 'number', url: 'url', date: 'date', time: 'time' }[
                            field.type
                        ] ?? 'text'
                    }
                    placeholder={field.placeholder}
                    value={value ?? ''}
                    onChange={(event) => onChange(event.target.value)}
                />
            );
    }

    return (
        <Labeled
            label={field.label}
            required={field.required}
            hint={error ? <span className="text-red-700">{error}</span> : field.description}
        >
            {control}
        </Labeled>
    );
}
