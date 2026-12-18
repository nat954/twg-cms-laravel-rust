import { Link } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import { api, type Json } from '../api';
import {
    EntryPicker,
    FieldSet,
    MediaPicker,
    MediaThumb,
    moved,
    uploadMedia,
    useRecords,
    useWindowFileDrop,
} from '../fields';
import { allows, useSession, languagesOf, useWorkingLanguage } from '../session';
import {
    Button,
    Card,
    Checkbox,
    formatDate,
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
import { StatusBadge } from './entries';

export function Dashboard() {
    const session = useSession();
    const { data, error } = useLoad('/dashboard');

    if (!data) {
        return <Loading error={error} />;
    }

    const stats: [string, number | string][] = [
        ...Object.values<Json>(data.data.entries).map((count): [string, string] => [
            count.name,
            `${count.published} published, ${count.draft} in progress`,
        ]),
        ['Media', data.data.media],
        ['Users', data.data.users],
    ];

    return (
        <div className="flex flex-col gap-4">
            <PageHeader title={`Welcome back, ${session.user.name}`} description={session.general.site_name} />
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                {stats.map(([label, value]) => (
                    <div key={label} className="rounded-lg border border-zinc-200 bg-white p-4">
                        <p className="text-xs font-medium tracking-wide text-zinc-500 uppercase">{label}</p>
                        <p className="mt-1 text-sm font-semibold text-zinc-900">{value}</p>
                    </div>
                ))}
            </div>
            <h2 className="text-sm font-semibold text-zinc-900">Recently edited</h2>
            <Table
                rows={data.data.recent}
                columns={[
                    {
                        label: 'Title',
                        render: (row) => (
                            <Link
                                href={`/admin/entries/${row.post_type}/${row.id}`}
                                className="font-medium text-emerald-800 hover:underline"
                            >
                                {row.title}
                            </Link>
                        ),
                    },
                    { label: 'Type', render: (row) => row.post_type },
                    { label: 'Status', render: (row) => <StatusBadge status={row.status} /> },
                    { label: 'Updated', render: (row) => formatDate(row.updated_at) },
                ]}
            />
        </div>
    );
}

export function OptionValues({ slug }: { slug: string }) {
    const { data, error } = useLoad(`/options-pages/${slug}/values`);
    const [values, setValues] = useState<Json>(null);
    const { run, busy } = useAction();

    useEffect(() => {
        if (data) {
            setValues(data.data ?? {});
        }
    }, [data]);

    if (!data || !values) {
        return <Loading error={error} />;
    }

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title={data.page.title}
                actions={
                    <Button
                        variant="primary"
                        disabled={busy}
                        onClick={() =>
                            void run(() => api('PUT', `/options-pages/${slug}/values`, { fields: values }), 'Saved.')
                        }
                    >
                        Save
                    </Button>
                }
            />
            {data.field_groups.length === 0 && (
                <Card>
                    <p className="text-sm text-zinc-600">
                        No fields yet. Create a field group with the location rule “Options page is equal to {slug}”.
                    </p>
                </Card>
            )}
            {data.field_groups.map((group: Json) => (
                <Card key={group.key} title={group.title}>
                    <FieldSet fields={group.fields} values={values} onChange={setValues} />
                </Card>
            ))}
        </div>
    );
}

export function MediaLibrary() {
    const session = useSession();
    const [search, setSearch] = useState('');
    const { data, error, reload } = useLoad(`/media?per_page=100&search=${encodeURIComponent(search)}`);
    const [editing, setEditing] = useState<Json>(null);
    const { run, busy } = useAction();

    const canUpload = allows(session, 'media.upload');
    const upload = (files: FileList | File[] | null) => {
        if (files?.length && canUpload) {
            void run(() => uploadMedia(files), 'Uploaded.').then(reload);
        }
    };
    const dragging = useWindowFileDrop(upload) && canUpload;

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title="Media"
                actions={
                    canUpload && (
                        <label className="inline-flex cursor-pointer items-center rounded-md bg-emerald-700 px-3 py-2 text-sm font-medium text-white hover:bg-emerald-800">
                            {busy ? 'Uploading…' : 'Upload files'}
                            <input
                                type="file"
                                multiple
                                className="hidden"
                                onChange={(event) => upload(event.target.files)}
                            />
                        </label>
                    )
                }
            />
            <Input
                className="max-w-xs"
                placeholder="Search…"
                value={search}
                onChange={(event) => setSearch(event.target.value)}
            />
            {data ? (
                <div className="grid grid-cols-2 gap-3 sm:grid-cols-4 lg:grid-cols-6">
                    {data.data.map((media: Json) => (
                        <button
                            key={media.id}
                            type="button"
                            onClick={() => setEditing(media)}
                            className="overflow-hidden rounded-lg border border-zinc-200 bg-white text-left hover:ring-2 hover:ring-emerald-600"
                        >
                            <MediaThumb media={media} />
                            <p className="truncate px-2 py-1.5 text-xs text-zinc-600">{media.filename}</p>
                        </button>
                    ))}
                    {data.data.length === 0 && (
                        <p className="col-span-full p-8 text-center text-sm text-zinc-500">
                            Drop files anywhere on this page, or use Upload.
                        </p>
                    )}
                </div>
            ) : (
                <Loading error={error} />
            )}
            {dragging && (
                <div className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center bg-emerald-900/40 p-6">
                    <div className="rounded-xl border-2 border-dashed border-white bg-emerald-700 px-10 py-8 text-lg font-semibold text-white shadow-xl">
                        Drop files to upload
                    </div>
                </div>
            )}
            {editing && (
                <Modal title={editing.filename} onClose={() => setEditing(null)}>
                    <code className="text-xs break-all text-zinc-600 select-all">{editing.url}</code>
                    {Object.keys(editing.sizes ?? {}).length > 0 && (
                        <p className="text-xs text-zinc-500">
                            Sizes:{' '}
                            {Object.entries<Json>(editing.sizes)
                                .map(([name, size]) => `${name} ${size.width}×${size.height}`)
                                .join(', ')}
                        </p>
                    )}
                    <Labeled label="Alt text">
                        <Input
                            value={editing.alt ?? ''}
                            onChange={(event) => setEditing({ ...editing, alt: event.target.value })}
                        />
                    </Labeled>
                    <Labeled label="Title">
                        <Input
                            value={editing.title ?? ''}
                            onChange={(event) => setEditing({ ...editing, title: event.target.value })}
                        />
                    </Labeled>
                    <Labeled label="Caption">
                        <Textarea
                            rows={2}
                            value={editing.caption ?? ''}
                            onChange={(event) => setEditing({ ...editing, caption: event.target.value })}
                        />
                    </Labeled>
                    <div className="flex justify-between">
                        <Button
                            variant="danger"
                            onClick={async () => {
                                const agreed = await confirmAction({
                                    title: 'Delete this file for good?',
                                    message: 'Anything that uses it will lose its image or download.',
                                    confirmLabel: 'Delete file',
                                    danger: true,
                                });

                                if (agreed) {
                                    void run(() => api('DELETE', `/media/${editing.id}`), 'Deleted.').then(() => {
                                        setEditing(null);
                                        reload();
                                    });
                                }
                            }}
                        >
                            Delete
                        </Button>
                        <Button
                            variant="primary"
                            onClick={() =>
                                void run(
                                    () =>
                                        api('PUT', `/media/${editing.id}`, {
                                            alt: editing.alt,
                                            title: editing.title,
                                            caption: editing.caption,
                                        }),
                                    'Saved.',
                                ).then(() => {
                                    setEditing(null);
                                    reload();
                                })
                            }
                        >
                            Save
                        </Button>
                    </div>
                </Modal>
            )}
        </div>
    );
}

export function Menus() {
    const { data, error, reload } = useLoad('/menus');
    const { run } = useAction();
    const languages = languagesOf(useSession());
    const working = useWorkingLanguage();

    if (!data) {
        return <Loading error={error} />;
    }

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title="Menus"
                actions={
                    <LinkButton variant="primary" href="/admin/menus/new">
                        Add menu
                    </LinkButton>
                }
            />
            <Table
                rows={data.data.filter((row: Json) => !working || (row.language ?? languages[0]?.code) === working)}
                columns={[
                    {
                        label: 'Name',
                        render: (row) => (
                            <Link
                                href={`/admin/menus/${row.slug}`}
                                className="font-medium text-emerald-800 hover:underline"
                            >
                                {row.name}
                            </Link>
                        ),
                    },
                    { label: 'Location', render: (row) => row.location ?? '' },
                    ...(languages.length > 0
                        ? [{ label: 'Language', render: (row: Json) => row.language ?? languages[0].code }]
                        : []),
                    { label: 'Items', render: (row) => row.items.length },
                    {
                        label: 'API',
                        render: (row) => <code className="text-xs">/api/v1/menus/{row.location ?? row.slug}</code>,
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
                                        title: `Delete ${row.name}?`,
                                        message: 'The menu and its items are removed for good.',
                                        confirmLabel: 'Delete menu',
                                        danger: true,
                                    })) && void run(() => api('DELETE', `/menus/${row.slug}`), 'Deleted.').then(reload)
                                }
                            >
                                Delete
                            </Button>
                        ),
                    },
                ]}
            />
        </div>
    );
}

export function MenuEditor({ slug }: { slug: string | null }) {
    const session = useSession();
    const { data, error } = useLoad(slug ? `/menus/${slug}` : null);
    const working = useWorkingLanguage();
    const [menu, setMenu] = useState<Json>(() =>
        slug ? null : { name: '', location: '', language: working || undefined, items: [], fields: {} },
    );
    const { run, busy } = useAction();

    useEffect(() => {
        if (data) {
            setMenu(data.data);
        }
    }, [data]);

    if (!menu) {
        return <Loading error={error} />;
    }

    const save = () =>
        run(async () => {
            const body = {
                name: menu.name,
                location: menu.location || null,
                language: menu.language || undefined,
                items: menu.items,
                fields: menu.fields ?? {},
            };

            if (slug) {
                setMenu((await api('PUT', `/menus/${slug}`, body)).data);
            } else {
                const created = await api('POST', '/menus', body);
                window.location.assign(`/admin/menus/${created.data.slug}`);
            }
        }, 'Saved.');

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title={slug ? 'Edit menu' : 'New menu'}
                actions={
                    <>
                        <LinkButton href="/admin/menus">Back</LinkButton>
                        <Button variant="primary" disabled={busy} onClick={() => void save()}>
                            Save
                        </Button>
                    </>
                }
            />
            <Card>
                <div className="grid gap-4 sm:grid-cols-2">
                    <Labeled label="Name" required>
                        <Input value={menu.name} onChange={(event) => setMenu({ ...menu, name: event.target.value })} />
                    </Labeled>
                    <Labeled label="Location" hint="The frontend asks for a menu by its location.">
                        <Select value={menu.location ?? ''} onChange={(value) => setMenu({ ...menu, location: value })}>
                            <option value="">None</option>
                            {session.general.menu_locations.map((location: Json) => (
                                <option key={location.slug} value={location.slug}>
                                    {location.name}
                                </option>
                            ))}
                        </Select>
                    </Labeled>
                    {languagesOf(session).length > 0 && (
                        <Labeled label="Language" hint="A location shows one menu for each language.">
                            <Select
                                value={menu.language ?? languagesOf(session)[0].code}
                                onChange={(value) => setMenu({ ...menu, language: value })}
                            >
                                {languagesOf(session).map((language) => (
                                    <option key={language.code} value={language.code}>
                                        {language.name}
                                    </option>
                                ))}
                            </Select>
                        </Labeled>
                    )}
                </div>
                {data?.field_definitions?.length > 0 && (
                    <FieldSet
                        fields={data.field_definitions}
                        values={menu.fields ?? {}}
                        onChange={(fields) => setMenu({ ...menu, fields })}
                    />
                )}
            </Card>
            <Card title="Items">
                <MenuItems
                    items={menu.items}
                    itemFields={data?.item_field_definitions ?? []}
                    onChange={(items) => setMenu({ ...menu, items })}
                />
            </Card>
        </div>
    );
}

function MenuItems({
    items,
    itemFields,
    onChange,
    nested = false,
}: {
    items: Json[];
    itemFields: Json[];
    onChange: (items: Json[]) => void;
    nested?: boolean;
}) {
    const replace = (index: number, item: Json) =>
        onChange(items.map((existing, at) => (at === index ? item : existing)));
    const blank = { id: '', label: '', url: '', children: [], fields: {} };

    return (
        <div className="flex flex-col gap-2">
            {items.length === 0 && !nested && <p className="text-sm text-zinc-500">This menu has no items yet.</p>}
            {items.map((item, index) => {
                const children: Json[] = item.children ?? [];

                return (
                    <div key={item.id || index} className="rounded-md border border-zinc-200 bg-white">
                        <div className="flex flex-col gap-2 p-3">
                            <div className="flex items-start gap-2">
                                <div className="grid flex-1 gap-2 sm:grid-cols-2">
                                    <MenuItemLink
                                        item={item}
                                        onChange={(link) => replace(index, { ...item, ...link })}
                                    />
                                    <Input
                                        aria-label="Label"
                                        placeholder={item.entry_id ? "Label (defaults to the entry's title)" : 'Label'}
                                        value={item.label ?? ''}
                                        onChange={(event) =>
                                            replace(index, { ...item, label: event.target.value || null })
                                        }
                                    />
                                </div>
                                <div className="flex items-center gap-1">
                                    <Button
                                        variant="ghost"
                                        disabled={index === 0}
                                        onClick={() => onChange(moved(items, index, index - 1))}
                                        aria-label="Move up"
                                    >
                                        ↑
                                    </Button>
                                    <Button
                                        variant="ghost"
                                        disabled={index === items.length - 1}
                                        onClick={() => onChange(moved(items, index, index + 1))}
                                        aria-label="Move down"
                                    >
                                        ↓
                                    </Button>
                                    <Button
                                        variant="ghost"
                                        onClick={() => onChange(items.filter((_, at) => at !== index))}
                                        aria-label="Remove"
                                    >
                                        ✕
                                    </Button>
                                </div>
                            </div>
                            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
                                <Checkbox
                                    label="Open in a new tab"
                                    checked={item.target === '_blank'}
                                    onChange={(on) => replace(index, { ...item, target: on ? '_blank' : null })}
                                />
                                <button
                                    type="button"
                                    className="cursor-pointer text-sm font-medium text-emerald-800 hover:underline"
                                    onClick={() => replace(index, { ...item, children: [...children, blank] })}
                                >
                                    + Add sub-item
                                </button>
                            </div>
                            {itemFields.length > 0 && (
                                <FieldSet
                                    fields={itemFields}
                                    values={item.fields ?? {}}
                                    onChange={(fields) => replace(index, { ...item, fields })}
                                />
                            )}
                        </div>
                        {children.length > 0 && (
                            <div className="rounded-b-md border-t border-zinc-200 bg-zinc-50 py-3 pr-3 pl-6">
                                <MenuItems
                                    nested
                                    items={children}
                                    itemFields={itemFields}
                                    onChange={(next) => replace(index, { ...item, children: next })}
                                />
                            </div>
                        )}
                    </div>
                );
            })}
            {!nested && (
                <div>
                    <Button onClick={() => onChange([...items, blank])}>+ Add item</Button>
                </div>
            )}
        </div>
    );
}

const entryPath = (id: number) => `/entries/${id}`;

/** One box that finds an entry to link to, or takes a typed address. */
function MenuItemLink({ item, onChange }: { item: Json; onChange: (link: Json) => void }) {
    const records = useRecords(item.entry_id ? [item.entry_id] : [], entryPath);
    const [results, setResults] = useState<Json[]>([]);
    const [open, setOpen] = useState(false);
    const typed: string = item.url ?? '';
    const searching = open && typed.trim() !== '' && !/^([/#?]|[a-z][a-z0-9+.-]*:)/i.test(typed.trim());

    useEffect(() => {
        if (!searching) {
            setResults([]);

            return;
        }

        let current = true;
        const timer = window.setTimeout(() => {
            void api('GET', `/entries?search=${encodeURIComponent(typed)}&per_page=8`).then(
                (loaded) => current && setResults(loaded.data),
            );
        }, 200);

        return () => {
            current = false;
            window.clearTimeout(timer);
        };
    }, [searching, typed]);

    if (item.entry_id) {
        const entry = records[item.entry_id];

        return (
            <div className="flex min-w-0 items-center justify-between gap-2 rounded-md border border-zinc-300 bg-zinc-50 py-0.5 pr-1 pl-3 text-sm">
                <span className="truncate">
                    {entry ? entry.title : `#${item.entry_id}`}
                    {entry && <span className="text-zinc-500"> · {entry.post_type}</span>}
                </span>
                <Button variant="ghost" onClick={() => onChange({ entry_id: null, url: '' })} aria-label="Change link">
                    ✕
                </Button>
            </div>
        );
    }

    return (
        <div className="relative">
            <Input
                aria-label="Link"
                placeholder="Search pages and posts, or type a URL"
                value={typed}
                onFocus={() => setOpen(true)}
                onBlur={() => setOpen(false)}
                onChange={(event) => {
                    setOpen(true);
                    onChange({ url: event.target.value });
                }}
            />
            {searching && results.length > 0 && (
                <ul className="absolute z-10 mt-1 max-h-60 w-full overflow-y-auto rounded-md border border-zinc-200 bg-white shadow-lg">
                    {results.map((entry) => (
                        <li key={entry.id}>
                            <button
                                type="button"
                                className="flex w-full cursor-pointer justify-between gap-3 px-3 py-2 text-left text-sm hover:bg-zinc-50"
                                onMouseDown={(event) => event.preventDefault()}
                                onClick={() => {
                                    setOpen(false);
                                    onChange({ entry_id: entry.id, url: null });
                                }}
                            >
                                <span className="truncate">{entry.title}</span>
                                <span className="shrink-0 text-zinc-500">{entry.post_type}</span>
                            </button>
                        </li>
                    ))}
                </ul>
            )}
        </div>
    );
}

export function SeoSettings() {
    const session = useSession();
    const { data, error } = useLoad('/seo/settings');
    const [settings, setSettings] = useState<Json>(null);
    const { run, busy } = useAction();

    useEffect(() => {
        if (data) {
            setSettings(data.data);
        }
    }, [data]);

    if (!settings) {
        return <Loading error={error} />;
    }

    const set = (patch: Json) => setSettings({ ...settings, ...patch });
    const text = (name: string, label: string, hint?: string) => (
        <Labeled label={label} hint={hint}>
            <Input value={settings[name] ?? ''} onChange={(event) => set({ [name]: event.target.value })} />
        </Labeled>
    );
    const graph = settings.knowledge_graph ?? {};
    const typeSeo = (slug: string) => settings.post_types?.[slug] ?? {};
    const setType = (slug: string, patch: Json) =>
        set({ post_types: { ...settings.post_types, [slug]: { ...typeSeo(slug), ...patch } } });

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title="SEO"
                description="Titles, social cards, schema, sitemap and robots.txt for the whole site."
                actions={
                    <Button
                        variant="primary"
                        disabled={busy}
                        onClick={() => void run(() => api('PUT', '/seo/settings', { settings }), 'Saved.')}
                    >
                        Save
                    </Button>
                }
            />
            <Card title="Titles and descriptions">
                <div className="grid gap-4 sm:grid-cols-2">
                    {text(
                        'title_template',
                        'Title template',
                        'Variables: %title% %sitename% %tagline% %sep% %excerpt% %currentyear%',
                    )}
                    {text('separator', 'Separator')}
                    {text('description_template', 'Description template')}
                    {text('homepage_title', 'Homepage title')}
                    {text('homepage_description', 'Homepage description')}
                    {text('breadcrumbs_home_label', 'Breadcrumbs home label')}
                </div>
            </Card>
            <Card title="Post types">
                {session.post_types.map((type) => (
                    <div
                        key={type.slug}
                        className="grid items-end gap-3 border-b border-zinc-100 pb-3 last:border-0 sm:grid-cols-[8rem_1fr_10rem_auto_auto]"
                    >
                        <span className="text-sm font-medium">{type.name}</span>
                        <Input
                            placeholder="Title template (default)"
                            value={typeSeo(type.slug).title_template ?? ''}
                            onChange={(event) => setType(type.slug, { title_template: event.target.value || null })}
                        />
                        <Input
                            placeholder="Schema type"
                            value={typeSeo(type.slug).schema_type ?? ''}
                            onChange={(event) => setType(type.slug, { schema_type: event.target.value || null })}
                        />
                        <Checkbox
                            label="noindex"
                            checked={Boolean(typeSeo(type.slug).noindex)}
                            onChange={(noindex) => setType(type.slug, { noindex })}
                        />
                        <Checkbox
                            label="Hide from sitemap"
                            checked={Boolean(typeSeo(type.slug).exclude_from_sitemap)}
                            onChange={(exclude_from_sitemap) => setType(type.slug, { exclude_from_sitemap })}
                        />
                    </div>
                ))}
            </Card>
            <Card title="Social and schema">
                <div className="grid gap-4 sm:grid-cols-2">
                    <Labeled label="Default social image">
                        <MediaPicker
                            value={settings.default_og_image}
                            onChange={(default_og_image) => set({ default_og_image })}
                        />
                    </Labeled>
                    <Labeled label="Logo">
                        <MediaPicker
                            value={graph.logo}
                            onChange={(logo) => set({ knowledge_graph: { ...graph, logo } })}
                        />
                    </Labeled>
                    <Labeled label="Twitter card">
                        <Select value={settings.twitter_card} onChange={(value) => set({ twitter_card: value })}>
                            <option value="summary_large_image">Large image</option>
                            <option value="summary">Summary</option>
                        </Select>
                    </Labeled>
                    {text('twitter_site', 'Twitter / X handle')}
                    <Labeled label="Site represents">
                        <Select
                            value={graph.kind || 'Organization'}
                            onChange={(value) => set({ knowledge_graph: { ...graph, kind: value } })}
                        >
                            <option>Organization</option>
                            <option>Person</option>
                        </Select>
                    </Labeled>
                    <Labeled label="Organization or person name">
                        <Input
                            value={graph.name ?? ''}
                            onChange={(event) => set({ knowledge_graph: { ...graph, name: event.target.value } })}
                        />
                    </Labeled>
                </div>
                <Labeled label="Social profiles" hint="One URL per line.">
                    <Textarea
                        rows={3}
                        value={(graph.same_as ?? []).join('\n')}
                        onChange={(event) =>
                            set({
                                knowledge_graph: { ...graph, same_as: event.target.value.split('\n').filter(Boolean) },
                            })
                        }
                    />
                </Labeled>
            </Card>
            <Card title="Crawling">
                <Checkbox
                    label="Discourage search engines from indexing this site"
                    checked={settings.noindex_site}
                    onChange={(noindex_site) => set({ noindex_site })}
                />
                <Checkbox
                    label="Serve an XML sitemap at /sitemap.xml"
                    checked={settings.sitemap_enabled}
                    onChange={(sitemap_enabled) => set({ sitemap_enabled })}
                />
                <Labeled label="robots.txt" hint="Leave blank to allow everything.">
                    <Textarea
                        className="font-mono"
                        value={settings.robots_txt}
                        onChange={(event) => set({ robots_txt: event.target.value })}
                    />
                </Labeled>
                <div className="grid gap-4 sm:grid-cols-2">
                    {['google-site-verification', 'msvalidate.01'].map((name) => (
                        <Labeled key={name} label={`Verification: ${name}`}>
                            <Input
                                value={settings.verification?.[name] ?? ''}
                                onChange={(event) =>
                                    set({ verification: { ...settings.verification, [name]: event.target.value } })
                                }
                            />
                        </Labeled>
                    ))}
                </div>
            </Card>
        </div>
    );
}

export function GeneralSettings({ roles }: { roles: Json[] }) {
    const session = useSession();
    const { data, error } = useLoad('/settings');
    const cache = useLoad('/cache');
    const [settings, setSettings] = useState<Json>(null);
    const { run, busy } = useAction();

    useEffect(() => {
        if (data) {
            setSettings(data.data);
        }
    }, [data]);

    if (!settings) {
        return <Loading error={error} />;
    }

    const set = (patch: Json) => setSettings({ ...settings, ...patch });
    const locations: Json[] = settings.menu_locations ?? [];
    const siteLanguages: Json[] = settings.languages ?? [];

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title="Settings"
                actions={
                    <Button
                        variant="primary"
                        disabled={busy}
                        onClick={() =>
                            void run(() => api('PUT', '/settings', { settings }), 'Saved.').then(session.reload)
                        }
                    >
                        Save
                    </Button>
                }
            />
            <Card title="Site">
                <div className="grid gap-4 sm:grid-cols-2">
                    <Labeled label="Site name">
                        <Input
                            value={settings.site_name}
                            onChange={(event) => set({ site_name: event.target.value })}
                        />
                    </Labeled>
                    <Labeled label="Tagline">
                        <Input value={settings.tagline} onChange={(event) => set({ tagline: event.target.value })} />
                    </Labeled>
                    <Labeled
                        label={settings.multilingual ? 'Default language' : 'Language'}
                        hint="A code such as en or fr."
                    >
                        <Input value={settings.language} onChange={(event) => set({ language: event.target.value })} />
                    </Labeled>
                    <Labeled label="Front page" hint="The page served at /.">
                        <EntryPicker
                            postTypes={['page']}
                            value={settings.front_page_id}
                            onChange={(front_page_id) => set({ front_page_id })}
                        />
                    </Labeled>
                </div>
            </Card>
            <Card title="Languages">
                <Checkbox
                    label="Translate content into several languages"
                    checked={Boolean(settings.multilingual)}
                    onChange={(multilingual) =>
                        set({
                            multilingual,
                            languages:
                                multilingual && siteLanguages.length === 0
                                    ? [{ code: settings.language, name: '', locale: '' }]
                                    : siteLanguages,
                        })
                    }
                />
                {settings.multilingual && (
                    <>
                        <p className="text-xs text-zinc-500">
                            Content in the default language keeps its addresses. Every other language lives under its
                            code, such as /fr/about.
                        </p>
                        {siteLanguages.map((language, index) => {
                            const replace = (patch: Json) =>
                                set({
                                    languages: siteLanguages.map((item, at) =>
                                        at === index ? { ...item, ...patch } : item,
                                    ),
                                });

                            return (
                                <div key={index} className="grid gap-2 sm:grid-cols-[6rem_1fr_8rem_auto]">
                                    <Input
                                        placeholder="Code"
                                        aria-label="Language code"
                                        value={language.code ?? ''}
                                        onChange={(event) => replace({ code: event.target.value.toLowerCase() })}
                                    />
                                    <Input
                                        placeholder="Name, such as Français"
                                        aria-label="Language name"
                                        value={language.name ?? ''}
                                        onChange={(event) => replace({ name: event.target.value })}
                                    />
                                    <Input
                                        placeholder="Locale (fr-FR)"
                                        aria-label="Locale"
                                        value={language.locale ?? ''}
                                        onChange={(event) => replace({ locale: event.target.value })}
                                    />
                                    <Button
                                        variant="ghost"
                                        aria-label="Remove language"
                                        disabled={language.code === settings.language}
                                        onClick={() =>
                                            set({ languages: siteLanguages.filter((_, at) => at !== index) })
                                        }
                                    >
                                        ✕
                                    </Button>
                                </div>
                            );
                        })}
                        <div>
                            <Button
                                onClick={() =>
                                    set({ languages: [...siteLanguages, { code: '', name: '', locale: '' }] })
                                }
                            >
                                Add language
                            </Button>
                        </div>
                    </>
                )}
            </Card>
            {session.site.primary && (
                <Card title="Sites">
                    <Checkbox
                        label="Run several websites from this install"
                        checked={Boolean(settings.multisite)}
                        onChange={(multisite) => set({ multisite })}
                    />
                    <p className="text-xs text-zinc-500">
                        Adds a Sites screen and a site switcher, so each website gets its own content, users and
                        domains. Turning this off hides them. Sites you already added keep running and keep their
                        content.
                    </p>
                </Card>
            )}
            <Card title="Frontend sign-ups">
                <Checkbox
                    label="Let visitors register through the API"
                    checked={settings.registration_enabled}
                    onChange={(registration_enabled) => set({ registration_enabled })}
                />
                <Labeled label="New users get the role">
                    <Select
                        className="max-w-xs"
                        value={settings.default_role}
                        onChange={(value) => set({ default_role: value })}
                    >
                        {roles.map((role) => (
                            <option key={role.slug} value={role.slug}>
                                {role.name}
                            </option>
                        ))}
                    </Select>
                </Labeled>
            </Card>
            <Card title="Menu locations">
                {locations.map((location, index) => (
                    <div key={index} className="grid gap-2 sm:grid-cols-[1fr_1fr_auto]">
                        <Input
                            placeholder="Slug"
                            value={location.slug}
                            onChange={(event) =>
                                set({
                                    menu_locations: locations.map((item, at) =>
                                        at === index ? { ...item, slug: event.target.value } : item,
                                    ),
                                })
                            }
                        />
                        <Input
                            placeholder="Name"
                            value={location.name}
                            onChange={(event) =>
                                set({
                                    menu_locations: locations.map((item, at) =>
                                        at === index ? { ...item, name: event.target.value } : item,
                                    ),
                                })
                            }
                        />
                        <Button
                            variant="ghost"
                            onClick={() => set({ menu_locations: locations.filter((_, at) => at !== index) })}
                            aria-label="Remove"
                        >
                            ✕
                        </Button>
                    </div>
                ))}
                <div>
                    <Button onClick={() => set({ menu_locations: [...locations, { slug: '', name: '' }] })}>
                        + Add location
                    </Button>
                </div>
            </Card>
            <Card
                title="Content cache"
                actions={
                    <Button
                        variant="danger"
                        onClick={() => void run(() => api('DELETE', '/cache'), 'Cache cleared.').then(cache.reload)}
                    >
                        Clear cache
                    </Button>
                }
            >
                <p className="text-sm text-zinc-600">
                    API responses are kept in memory and cleared automatically whenever content changes.
                </p>
                {cache.data && (
                    <pre className="rounded bg-zinc-100 p-3 text-xs">{JSON.stringify(cache.data.data, null, 2)}</pre>
                )}
            </Card>
        </div>
    );
}
