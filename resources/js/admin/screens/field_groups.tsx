import { Link, router } from '@inertiajs/react';
import { useEffect, useState, type ReactNode } from 'react';
import { api, type Json } from '../api';
import { LayoutThumbnail, MediaPicker, moved } from '../fields';
import { allows, useSession } from '../session';
import {
    Badge,
    Button,
    Card,
    Checkbox,
    Input,
    Labeled,
    LinkButton,
    Loading,
    Modal,
    PageHeader,
    Select,
    Table,
    Textarea,
    useAction,
    useLoad,
    confirmAction,
} from '../ui';

const fieldTypes: [string, string[]][] = [
    ['Basic', ['text', 'textarea', 'number', 'range', 'email', 'url', 'password']],
    ['Content', ['wysiwyg', 'oembed', 'image', 'file', 'gallery']],
    ['Choice', ['select', 'checkbox', 'radio', 'button_group', 'true_false']],
    ['Relational', ['link', 'post_object', 'page_link', 'relationship', 'user']],
    ['Advanced', ['google_map', 'date_picker', 'date_time_picker', 'time_picker', 'color_picker', 'icon_picker']],
    ['Layout', ['message', 'accordion', 'tab', 'group', 'repeater', 'flexible_content', 'clone']],
];

const fieldTypeNames: Record<string, string> = {
    textarea: 'Text area',
    url: 'URL',
    wysiwyg: 'WYSIWYG editor',
    oembed: 'oEmbed',
    true_false: 'True / false',
    google_map: 'Google map',
};

function titled(type: string): string {
    const words = type.replaceAll('_', ' ');

    return words.charAt(0).toUpperCase() + words.slice(1);
}

const withChoices = ['select', 'checkbox', 'radio', 'button_group'];
const withRange = ['number', 'range', 'repeater', 'gallery', 'relationship', 'flexible_content'];
const withPostTypes = ['post_object', 'page_link', 'relationship'];
const withMultiple = ['select', 'post_object', 'page_link', 'user'];

function nameFrom(label: string): string {
    return label
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '_')
        .replace(/^_+|_+$/g, '');
}

function newKey(prefix: string): string {
    return `${prefix}_${Math.random().toString(16).slice(2, 15)}`;
}

export function FieldGroups() {
    const { data, error, reload } = useLoad('/field-groups');
    const [importing, setImporting] = useState(false);
    const { run } = useAction();

    if (!data) {
        return <Loading error={error} />;
    }

    const download = () =>
        run(async () => {
            const exported = await api('GET', '/field-groups/export');
            const link = document.createElement('a');
            link.href = URL.createObjectURL(
                new Blob([JSON.stringify(exported.data ?? exported, null, 2)], { type: 'application/json' }),
            );
            link.download = 'field-groups.json';
            link.click();
            URL.revokeObjectURL(link.href);
        });

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title="Field groups"
                description="Custom fields for entries, options pages, users and menus. Compatible with ACF JSON."
                actions={
                    <>
                        <Button onClick={() => setImporting(true)}>Import</Button>
                        <Button onClick={() => void download()}>Export</Button>
                        <LinkButton variant="primary" href="/admin/field-groups/new">
                            Add field group
                        </LinkButton>
                    </>
                }
            />
            <Table
                rows={data.data}
                columns={[
                    {
                        label: 'Title',
                        render: (row) => (
                            <Link
                                href={`/admin/field-groups/${row.id}`}
                                className="font-medium text-emerald-800 hover:underline"
                            >
                                {row.title}
                            </Link>
                        ),
                    },
                    { label: 'Key', render: (row) => <code className="text-xs">{row.key}</code> },
                    { label: 'Fields', render: (row) => row.fields.length },
                    {
                        label: 'Shown on',
                        render: (row) =>
                            row.location
                                .map((group: Json[]) =>
                                    group.map((rule) => `${rule.param} ${rule.operator} ${rule.value}`).join(' and '),
                                )
                                .join(' or '),
                    },
                    {
                        label: 'Status',
                        render: (row) => (row.active ? <Badge tone="green">Active</Badge> : <Badge>Inactive</Badge>),
                    },
                    {
                        label: '',
                        className: 'text-right',
                        render: (row) => (
                            <Button
                                variant="ghost"
                                className="text-red-700"
                                onClick={async () =>
                                    (await confirmAction({
                                        title: `Delete ${row.title}?`,
                                        message: 'Stored values are kept but no longer shown.',
                                        confirmLabel: 'Delete field group',
                                        danger: true,
                                    })) &&
                                    void run(() => api('DELETE', `/field-groups/${row.id}`), 'Deleted.').then(reload)
                                }
                            >
                                Delete
                            </Button>
                        ),
                    },
                ]}
            />
            {importing && (
                <ImportDialog
                    onClose={() => setImporting(false)}
                    onDone={() => {
                        setImporting(false);
                        reload();
                    }}
                />
            )}
        </div>
    );
}

function ImportDialog({ onClose, onDone }: { onClose: () => void; onDone: () => void }) {
    const [text, setText] = useState('');
    const { run, busy } = useAction();

    return (
        <Modal wide title="Import field groups" onClose={onClose}>
            <p className="text-sm text-zinc-600">
                Paste an ACF “Export as JSON” file, or an export from this CMS. Groups with a matching key are replaced.
            </p>
            <input
                type="file"
                accept="application/json,.json"
                onChange={(event) => void event.target.files?.[0]?.text().then(setText)}
                className="text-sm"
            />
            <Textarea rows={12} className="font-mono" value={text} onChange={(event) => setText(event.target.value)} />
            <div className="flex justify-end">
                <Button
                    variant="primary"
                    disabled={busy || !text.trim()}
                    onClick={() =>
                        void run(
                            () => api('POST', '/field-groups/import', { groups: JSON.parse(text) }),
                            'Imported.',
                        ).then((done) => done && onDone())
                    }
                >
                    Import
                </Button>
            </div>
        </Modal>
    );
}

export function FieldGroupEditor({ id }: { id: number | null }) {
    const { data, error } = useLoad(id ? `/field-groups/${id}` : null);
    const [group, setGroup] = useState<Json>(() =>
        id
            ? null
            : {
                  title: '',
                  fields: [],
                  location: [[{ param: 'post_type', operator: '==', value: 'page' }]],
                  position: 'normal',
                  active: true,
                  show_in_api: true,
                  menu_order: 0,
              },
    );
    const { run, busy } = useAction();

    useEffect(() => {
        if (data) {
            setGroup(data.data);
        }
    }, [data]);

    if (!group) {
        return <Loading error={error} />;
    }

    const set = (patch: Json) => setGroup({ ...group, ...patch });

    const save = () =>
        run(async () => {
            const body = {
                key: group.key || undefined,
                title: group.title,
                description: group.description || null,
                fields: group.fields,
                location: group.location,
                menu_order: Number(group.menu_order ?? 0),
                position: group.position,
                active: group.active,
                show_in_api: group.show_in_api,
            };

            if (id) {
                setGroup((await api('PUT', `/field-groups/${id}`, body)).data);
            } else {
                const created = await api('POST', '/field-groups', body);
                router.visit(`/admin/field-groups/${created.data.id}`);
            }
        }, 'Saved.');

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title={id ? 'Edit field group' : 'New field group'}
                actions={
                    <>
                        <LinkButton href="/admin/field-groups">Back</LinkButton>
                        <Button variant="primary" disabled={busy} onClick={() => void save()}>
                            Save
                        </Button>
                    </>
                }
            />
            <Card>
                <Labeled label="Title" required>
                    <Input value={group.title} onChange={(event) => set({ title: event.target.value })} />
                </Labeled>
            </Card>
            <Card title="Fields">
                <FieldBuilder fields={group.fields} onChange={(fields) => set({ fields })} />
            </Card>
            <Card title="Location">
                <p className="text-sm text-zinc-600">Show this field group if</p>
                <LocationRules rules={group.location} onChange={(location) => set({ location })} />
            </Card>
            <Card title="Settings">
                <div className="grid gap-4 sm:grid-cols-3">
                    <Labeled label="Position">
                        <Select value={group.position} onChange={(value) => set({ position: value })}>
                            <option value="normal">Below the content</option>
                            <option value="acf_after_title">After the title</option>
                            <option value="side">Sidebar</option>
                        </Select>
                    </Labeled>
                    <Labeled label="Order">
                        <Input
                            type="number"
                            value={group.menu_order ?? 0}
                            onChange={(event) => set({ menu_order: event.target.value })}
                        />
                    </Labeled>
                    <Labeled label="Key" hint="Used by clone fields and imports.">
                        <Input
                            value={group.key ?? ''}
                            disabled={Boolean(id)}
                            placeholder="Generated"
                            onChange={(event) => set({ key: event.target.value })}
                        />
                    </Labeled>
                </div>
                <Checkbox label="Active" checked={group.active} onChange={(active) => set({ active })} />
                <Checkbox
                    label="Include these fields in the content API"
                    checked={group.show_in_api}
                    onChange={(show_in_api) => set({ show_in_api })}
                />
            </Card>
        </div>
    );
}

/**
 * Stands in for a screen's custom fields while it has none, and builds the
 * first field group for it in place.
 */
export function FirstFields({
    title,
    rule,
    onCreated,
}: {
    title: string;
    rule: { param: string; value: string };
    onCreated: () => void;
}) {
    const session = useSession();
    const [fields, setFields] = useState<Json[] | null>(null);
    const { run, busy } = useAction();

    if (!allows(session, 'fields.manage')) {
        return (
            <Card>
                <p className="text-sm text-zinc-600">
                    No custom fields yet. Someone who manages field groups can add some.
                </p>
            </Card>
        );
    }

    if (!fields) {
        return (
            <Card>
                <div className="flex flex-col items-center gap-3 py-6 text-center">
                    <p className="text-sm text-zinc-600">No custom fields yet.</p>
                    <Button
                        variant="primary"
                        onClick={() => setFields([{ key: newKey('field'), label: '', name: '', type: 'text' }])}
                    >
                        Add fields
                    </Button>
                </div>
            </Card>
        );
    }

    const save = () =>
        run(async () => {
            await api('POST', '/field-groups', {
                title,
                fields,
                location: [[{ param: rule.param, operator: '==', value: rule.value }]],
            });
            onCreated();
        }, 'Fields added.');

    return (
        <Card
            title="Add fields"
            actions={
                <>
                    <Button variant="ghost" onClick={() => setFields(null)}>
                        Cancel
                    </Button>
                    <Button variant="primary" disabled={busy || fields.length === 0} onClick={() => void save()}>
                        Save fields
                    </Button>
                </>
            }
        >
            <FieldBuilder fields={fields} onChange={setFields} initiallyOpen={0} />
        </Card>
    );
}

/** A link from a screen's custom fields to the field group that defines them. */
export function EditFieldsLink({ group }: { group: Json }) {
    const session = useSession();

    if (!allows(session, 'fields.manage')) {
        return null;
    }

    return (
        <Link href={`/admin/field-groups/${group.id}`} className="text-xs font-medium text-emerald-800 hover:underline">
            Edit fields
        </Link>
    );
}

function FieldBuilder({
    fields,
    onChange,
    initiallyOpen = null,
}: {
    fields: Json[];
    onChange: (fields: Json[]) => void;
    initiallyOpen?: number | null;
}) {
    const [open, setOpen] = useState<number | null>(initiallyOpen);
    const replace = (index: number, field: Json) =>
        onChange(fields.map((existing, at) => (at === index ? field : existing)));

    return (
        <div className="flex flex-col gap-2">
            {fields.map((field, index) => (
                <div key={field.key || index} className="rounded-md border border-zinc-200 bg-white">
                    <div className="flex items-center justify-between gap-2 px-3 py-2">
                        <button
                            type="button"
                            className="flex min-w-0 flex-1 items-center gap-3 text-left"
                            onClick={() => setOpen(open === index ? null : index)}
                        >
                            <span className="truncate text-sm font-medium">{field.label || '(no label)'}</span>
                            <code className="text-xs text-zinc-500">{field.name}</code>
                            <Badge>{field.type}</Badge>
                            {field.required && <Badge tone="amber">required</Badge>}
                        </button>
                        <div className="flex gap-1">
                            <Button
                                variant="ghost"
                                disabled={index === 0}
                                onClick={() => onChange(moved(fields, index, index - 1))}
                                aria-label="Move up"
                            >
                                ↑
                            </Button>
                            <Button
                                variant="ghost"
                                disabled={index === fields.length - 1}
                                onClick={() => onChange(moved(fields, index, index + 1))}
                                aria-label="Move down"
                            >
                                ↓
                            </Button>
                            <Button
                                variant="ghost"
                                onClick={() => onChange(fields.filter((_, at) => at !== index))}
                                aria-label="Remove"
                            >
                                ✕
                            </Button>
                        </div>
                    </div>
                    {open === index && (
                        <div className="flex flex-col gap-4 border-t border-zinc-200 bg-zinc-50/60 p-3">
                            <FieldSettings field={field} onChange={(next) => replace(index, next)} />
                        </div>
                    )}
                </div>
            ))}
            <div>
                <Button
                    onClick={() => {
                        onChange([...fields, { key: newKey('field'), label: '', name: '', type: 'text' }]);
                        setOpen(fields.length);
                    }}
                >
                    + Add field
                </Button>
            </div>
        </div>
    );
}

function FieldSettings({ field, onChange }: { field: Json; onChange: (field: Json) => void }) {
    const set = (patch: Json) => onChange({ ...field, ...patch });
    const choices: Json[] = field.choices ?? [];
    const choiceText = Array.isArray(choices)
        ? choices
              .map((choice) => (choice.value === choice.label ? choice.value : `${choice.value} : ${choice.label}`))
              .join('\n')
        : '';
    const layouts: Json[] = Array.isArray(field.layouts) ? field.layouts : Object.values(field.layouts ?? {});

    return (
        <>
            <div className="grid gap-4 sm:grid-cols-3">
                <Labeled label="Label">
                    <Input
                        value={field.label ?? ''}
                        onChange={(event) =>
                            set({
                                label: event.target.value,
                                name:
                                    !field.name || field.name === nameFrom(field.label ?? '')
                                        ? nameFrom(event.target.value)
                                        : field.name,
                            })
                        }
                    />
                </Labeled>
                <Labeled label="Name" hint="The key in the API response.">
                    <Input value={field.name ?? ''} onChange={(event) => set({ name: event.target.value })} />
                </Labeled>
                <Labeled label="Type">
                    <Select value={field.type} onChange={(value) => set({ type: value })}>
                        {fieldTypes.map(([heading, types]) => (
                            <optgroup key={heading} label={heading}>
                                {types.map((type) => (
                                    <option key={type} value={type}>
                                        {fieldTypeNames[type] ?? titled(type)}
                                    </option>
                                ))}
                            </optgroup>
                        ))}
                    </Select>
                </Labeled>
            </div>
            <Labeled label="Instructions">
                <Input
                    value={field.instructions ?? ''}
                    onChange={(event) => set({ instructions: event.target.value || undefined })}
                />
            </Labeled>
            <div className="flex flex-wrap gap-5">
                <Checkbox
                    label="Required"
                    checked={Boolean(field.required)}
                    onChange={(required) => set({ required })}
                />
                {withMultiple.includes(field.type) && (
                    <Checkbox
                        label="Allow several"
                        checked={Boolean(field.multiple)}
                        onChange={(multiple) => set({ multiple })}
                    />
                )}
            </div>
            {withChoices.includes(field.type) && (
                <Labeled
                    label="Choices"
                    hint="One per line. Use “value : Label” to store a different value from the label shown."
                >
                    <Textarea
                        key={field.key}
                        defaultValue={choiceText}
                        onBlur={(event) =>
                            set({
                                choices: event.target.value
                                    .split('\n')
                                    .map((line) => line.trim())
                                    .filter(Boolean)
                                    .map((line) => {
                                        const [value, ...label] = line.split(' : ');

                                        return { value: value.trim(), label: label.join(' : ').trim() || value.trim() };
                                    }),
                            })
                        }
                    />
                </Labeled>
            )}
            {withRange.includes(field.type) && (
                <div className="grid gap-4 sm:grid-cols-2">
                    <Labeled label="Minimum">
                        <Input
                            type="number"
                            value={field.min ?? ''}
                            onChange={(event) =>
                                set({ min: event.target.value === '' ? undefined : Number(event.target.value) })
                            }
                        />
                    </Labeled>
                    <Labeled label="Maximum">
                        <Input
                            type="number"
                            value={field.max ?? ''}
                            onChange={(event) =>
                                set({ max: event.target.value === '' ? undefined : Number(event.target.value) })
                            }
                        />
                    </Labeled>
                </div>
            )}
            {withPostTypes.includes(field.type) && (
                <Labeled label="Limit to post types" hint="Comma separated slugs. Leave blank for all.">
                    <Input
                        value={(field.post_type ?? []).join(', ')}
                        onChange={(event) =>
                            set({
                                post_type: event.target.value
                                    .split(',')
                                    .map((slug) => slug.trim())
                                    .filter(Boolean),
                            })
                        }
                    />
                </Labeled>
            )}
            {field.type === 'message' && (
                <Labeled label="Message">
                    <Textarea value={field.message ?? ''} onChange={(event) => set({ message: event.target.value })} />
                </Labeled>
            )}
            {field.type === 'clone' && (
                <Labeled label="Fields to clone" hint="Pick whole field groups or single fields to copy in here.">
                    <ClonePicker chosen={field.clone ?? []} onChange={(clone) => set({ clone })} />
                </Labeled>
            )}
            {(field.type === 'group' || field.type === 'repeater') && (
                <Labeled label="Sub fields">
                    <SubFields>
                        <FieldBuilder fields={field.sub_fields ?? []} onChange={(sub_fields) => set({ sub_fields })} />
                    </SubFields>
                </Labeled>
            )}
            {field.type === 'flexible_content' && (
                <Labeled label="Layouts">
                    <LayoutBuilder layouts={layouts} onChange={(next) => set({ layouts: next })} />
                </Labeled>
            )}
        </>
    );
}

function SubFields({ children }: { children: ReactNode }) {
    return <div className="border-l-2 border-emerald-300 pl-3">{children}</div>;
}

function duplicated(node: Json, prefix: string): Json {
    return {
        ...node,
        key: newKey(prefix),
        sub_fields: node.sub_fields?.map((field: Json) => duplicated(field, 'field')),
        layouts: node.layouts?.map((layout: Json) => duplicated(layout, 'layout')),
    };
}

function LayoutBuilder({ layouts, onChange }: { layouts: Json[]; onChange: (layouts: Json[]) => void }) {
    const [open, setOpen] = useState<number | null>(null);

    return (
        <div className="flex flex-col gap-3">
            {layouts.map((layout, index) => {
                const replace = (patch: Json) =>
                    onChange(layouts.map((existing, at) => (at === index ? { ...layout, ...patch } : existing)));
                const categories: string[] = layout.acfe_flexible_category ?? [];
                const count = (layout.sub_fields ?? []).length;

                return (
                    <div
                        key={layout.key || index}
                        className="overflow-hidden rounded-md border border-zinc-300 bg-white shadow-sm"
                    >
                        <div className="flex items-center justify-between gap-2 border-l-4 border-l-emerald-600 bg-zinc-100 py-2 pr-2 pl-3">
                            <button
                                type="button"
                                aria-expanded={open === index}
                                className="flex min-w-0 flex-1 items-center gap-3 text-left"
                                onClick={() => setOpen(open === index ? null : index)}
                            >
                                <LayoutThumbnail
                                    id={layout.acfe_flexible_thumbnail}
                                    label={layout.label}
                                    className="h-9 w-14 shrink-0 rounded"
                                />
                                <span className="text-[11px] font-semibold tracking-wide text-emerald-800 uppercase">
                                    Layout
                                </span>
                                <span className="truncate text-sm font-semibold text-zinc-900">
                                    {layout.label || '(no label)'}
                                </span>
                                <code className="text-xs text-zinc-500">{layout.name}</code>
                                <Badge>{count === 1 ? '1 field' : `${count} fields`}</Badge>
                                {categories.map((category) => (
                                    <Badge key={category}>{category}</Badge>
                                ))}
                            </button>
                            <div className="flex gap-1">
                                <Button
                                    variant="ghost"
                                    disabled={index === 0}
                                    onClick={() => onChange(moved(layouts, index, index - 1))}
                                    aria-label="Move layout up"
                                >
                                    ↑
                                </Button>
                                <Button
                                    variant="ghost"
                                    disabled={index === layouts.length - 1}
                                    onClick={() => onChange(moved(layouts, index, index + 1))}
                                    aria-label="Move layout down"
                                >
                                    ↓
                                </Button>
                                <Button
                                    variant="ghost"
                                    title="Duplicate"
                                    aria-label="Duplicate layout"
                                    onClick={() =>
                                        onChange([
                                            ...layouts.slice(0, index + 1),
                                            {
                                                ...duplicated(layout, 'layout'),
                                                label: `${layout.label ?? ''} copy`.trim(),
                                                name: `${layout.name ?? ''}_copy`,
                                            },
                                            ...layouts.slice(index + 1),
                                        ])
                                    }
                                >
                                    ⧉
                                </Button>
                                <Button
                                    variant="ghost"
                                    onClick={() => onChange(layouts.filter((_, at) => at !== index))}
                                    aria-label="Remove layout"
                                >
                                    ✕
                                </Button>
                            </div>
                        </div>
                        {open === index && (
                            <div className="flex flex-col gap-4 border-t border-zinc-200 p-3">
                                <div className="grid gap-4 sm:grid-cols-3">
                                    <Labeled label="Layout label">
                                        <Input
                                            value={layout.label ?? ''}
                                            onChange={(event) =>
                                                replace({
                                                    label: event.target.value,
                                                    name:
                                                        !layout.name || layout.name === nameFrom(layout.label ?? '')
                                                            ? nameFrom(event.target.value)
                                                            : layout.name,
                                                })
                                            }
                                        />
                                    </Labeled>
                                    <Labeled label="Name" hint="The acf_fc_layout value in the API.">
                                        <Input
                                            value={layout.name ?? ''}
                                            onChange={(event) => replace({ name: event.target.value })}
                                        />
                                    </Labeled>
                                    <Labeled
                                        label="Categories"
                                        hint="Comma separated. Used to filter the layout picker."
                                    >
                                        <Input
                                            key={layout.key}
                                            defaultValue={categories.join(', ')}
                                            onBlur={(event) =>
                                                replace({
                                                    acfe_flexible_category: event.target.value
                                                        .split(',')
                                                        .map((category) => category.trim())
                                                        .filter(Boolean),
                                                })
                                            }
                                        />
                                    </Labeled>
                                </div>
                                <Labeled label="Thumbnail" hint="Shown to editors when they choose a layout.">
                                    <MediaPicker
                                        value={layout.acfe_flexible_thumbnail}
                                        onChange={(acfe_flexible_thumbnail) => replace({ acfe_flexible_thumbnail })}
                                    />
                                </Labeled>
                                <Labeled label="Fields in this layout">
                                    <SubFields>
                                        <FieldBuilder
                                            fields={layout.sub_fields ?? []}
                                            onChange={(sub_fields) => replace({ sub_fields })}
                                        />
                                    </SubFields>
                                </Labeled>
                            </div>
                        )}
                    </div>
                );
            })}
            <div>
                <Button
                    onClick={() => {
                        onChange([...layouts, { key: newKey('layout'), name: '', label: '', sub_fields: [] }]);
                        setOpen(layouts.length);
                    }}
                >
                    + Add layout
                </Button>
            </div>
        </div>
    );
}

interface Cloneable {
    key: string;
    label: string;
}

function cloneable(fields: Json[], trail: string[] = []): Cloneable[] {
    return fields.flatMap((field) => {
        const path = [...trail, field.label || field.name || field.key];

        return [
            {
                key: field.key,
                label: `${path.join(' › ')} (${fieldTypeNames[field.type] ?? titled(field.type ?? 'text')})`,
            },
            ...cloneable(field.sub_fields ?? [], path),
            ...(field.layouts ?? []).flatMap((layout: Json) =>
                cloneable(layout.sub_fields ?? [], [...path, layout.label || layout.name]),
            ),
        ].filter((entry) => entry.key);
    });
}

function ClonePicker({ chosen, onChange }: { chosen: string[]; onChange: (chosen: string[]) => void }) {
    const { data } = useLoad('/field-groups');
    const groups: Json[] = data?.data ?? [];
    const sections = groups.map((group) => ({
        title: group.title as string,
        entries: [{ key: group.key, label: `All fields from ${group.title}` }, ...cloneable(group.fields ?? [])],
    }));
    const labels = new Map(sections.flatMap((section) => section.entries.map((entry) => [entry.key, entry.label])));

    return (
        <div className="flex flex-col gap-2">
            {chosen.length > 0 && (
                <ul className="flex flex-wrap gap-1.5">
                    {chosen.map((key) => (
                        <li
                            key={key}
                            className="flex items-center gap-1.5 rounded-full bg-emerald-50 py-1 pr-1.5 pl-3 text-sm text-emerald-900"
                        >
                            {labels.get(key) ?? key}
                            <button
                                type="button"
                                aria-label={`Remove ${labels.get(key) ?? key}`}
                                onClick={() => onChange(chosen.filter((item) => item !== key))}
                                className="rounded-full px-1 text-xs hover:bg-emerald-100"
                            >
                                ✕
                            </button>
                        </li>
                    ))}
                </ul>
            )}
            <Select
                value=""
                placeholder="Search for a field group or field…"
                aria-label="Add a field to clone"
                onChange={(key) => onChange([...chosen, key])}
            >
                {sections.map((section) => (
                    <optgroup key={section.title} label={section.title}>
                        {section.entries
                            .filter((entry) => !chosen.includes(entry.key))
                            .map((entry) => (
                                <option key={entry.key} value={entry.key}>
                                    {entry.label}
                                </option>
                            ))}
                    </optgroup>
                ))}
            </Select>
        </div>
    );
}

const params: [string, string][] = [
    ['post_type', 'Post type'],
    ['page_template', 'Page template'],
    ['page_type', 'Page type'],
    ['page', 'Entry ID'],
    ['page_parent', 'Parent entry ID'],
    ['options_page', 'Options page'],
    ['taxonomy', 'Taxonomy'],
    ['user_role', 'User role'],
    ['nav_menu', 'Menu'],
    ['nav_menu_item', 'Menu item'],
];

function LocationRules({ rules, onChange }: { rules: Json[][]; onChange: (rules: Json[][]) => void }) {
    const session = useSession();
    const blank = { param: 'post_type', operator: '==', value: 'page' };

    const suggestions = (param: string): string[] => {
        switch (param) {
            case 'post_type':
                return ['all', ...session.post_types.map((type) => type.slug)];
            case 'page_type':
                return ['front_page', 'top_level', 'child'];
            case 'options_page':
                return session.options_pages.map((page) => page.slug);
            case 'taxonomy':
                return ['all', ...session.taxonomies.map((taxonomy) => taxonomy.slug)];
            case 'nav_menu':
            case 'nav_menu_item':
                return ['all', ...session.general.menu_locations.map((location: Json) => `location/${location.slug}`)];
            default:
                return [];
        }
    };

    return (
        <div className="flex flex-col gap-3">
            {rules.map((group, groupIndex) => (
                <div key={groupIndex} className="flex flex-col gap-2">
                    {groupIndex > 0 && <span className="text-xs font-semibold text-zinc-500 uppercase">or</span>}
                    {group.map((rule, ruleIndex) => {
                        const replace = (patch: Json) =>
                            onChange(
                                rules.map((existing, at) =>
                                    at === groupIndex
                                        ? existing.map((item, itemAt) =>
                                              itemAt === ruleIndex ? { ...rule, ...patch } : item,
                                          )
                                        : existing,
                                ),
                            );
                        const listId = `location-${groupIndex}-${ruleIndex}`;

                        return (
                            <div key={ruleIndex} className="grid gap-2 sm:grid-cols-[1fr_10rem_1fr_auto]">
                                <Select value={rule.param} onChange={(value) => replace({ param: value, value: '' })}>
                                    {params.map(([value, label]) => (
                                        <option key={value} value={value}>
                                            {label}
                                        </option>
                                    ))}
                                </Select>
                                <Select value={rule.operator} onChange={(value) => replace({ operator: value })}>
                                    <option value="==">is equal to</option>
                                    <option value="!=">is not equal to</option>
                                </Select>
                                <Input
                                    list={listId}
                                    value={rule.value}
                                    onChange={(event) => replace({ value: event.target.value })}
                                />
                                <datalist id={listId}>
                                    {suggestions(rule.param).map((value) => (
                                        <option key={value} value={value} />
                                    ))}
                                </datalist>
                                <div className="flex gap-1">
                                    <Button
                                        onClick={() =>
                                            onChange(
                                                rules.map((existing, at) =>
                                                    at === groupIndex ? [...existing, blank] : existing,
                                                ),
                                            )
                                        }
                                    >
                                        and
                                    </Button>
                                    <Button
                                        variant="ghost"
                                        aria-label="Remove rule"
                                        onClick={() =>
                                            onChange(
                                                rules
                                                    .map((existing, at) =>
                                                        at === groupIndex
                                                            ? existing.filter((_, itemAt) => itemAt !== ruleIndex)
                                                            : existing,
                                                    )
                                                    .filter((existing) => existing.length > 0),
                                            )
                                        }
                                    >
                                        ✕
                                    </Button>
                                </div>
                            </div>
                        );
                    })}
                </div>
            ))}
            <div>
                <Button onClick={() => onChange([...rules, [blank]])}>Add rule group</Button>
            </div>
        </div>
    );
}
