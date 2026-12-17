import { Link, router } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import { api, query, type Json } from '../api';
import { EntryPicker, FieldSet, MediaPicker, RichText } from '../fields';
import { allows, useSession } from '../session';
import {
    Badge,
    Button,
    Card,
    Checkbox,
    formatDate,
    Input,
    Labeled,
    LinkButton,
    Loading,
    PageHeader,
    Pager,
    Select,
    Table,
    Textarea,
    useAction,
    useLoad,
} from '../ui';

const statuses = ['draft', 'pending', 'published', 'private', 'trash'];
const tones: Record<string, 'zinc' | 'green' | 'amber' | 'red'> = {
    published: 'green',
    pending: 'amber',
    trash: 'red',
};

export function StatusBadge({ status }: { status: string }) {
    return <Badge tone={tones[status] ?? 'zinc'}>{status}</Badge>;
}

export function Entries({ type }: { type: Json }) {
    const [page, setPage] = useState(1);
    const [search, setSearch] = useState('');
    const [status, setStatus] = useState('');
    const { data, error } = useLoad(`/entries${query({ post_type: type.slug, page, search, status })}`);

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title={type.name}
                description={type.description}
                actions={
                    <LinkButton variant="primary" href={`/admin/entries/${type.slug}/new`}>
                        Add {type.singular_name.toLowerCase()}
                    </LinkButton>
                }
            />
            <div className="flex flex-wrap gap-2">
                <Input
                    className="max-w-xs"
                    placeholder="Search…"
                    value={search}
                    onChange={(event) => {
                        setSearch(event.target.value);
                        setPage(1);
                    }}
                />
                <Select
                    className="max-w-40"
                    value={status}
                    aria-label="Status"
                    onChange={(event) => {
                        setStatus(event.target.value);
                        setPage(1);
                    }}
                >
                    <option value="">Any status</option>
                    {statuses.map((option) => (
                        <option key={option} value={option}>
                            {option}
                        </option>
                    ))}
                </Select>
            </div>
            {data ? (
                <>
                    <Table
                        rows={data.data}
                        empty={`No ${type.name.toLowerCase()} yet.`}
                        columns={[
                            {
                                label: 'Title',
                                render: (row) => (
                                    <Link
                                        href={`/admin/entries/${type.slug}/${row.id}`}
                                        className="font-medium text-emerald-800 hover:underline"
                                    >
                                        {row.title}
                                    </Link>
                                ),
                            },
                            {
                                label: 'Path',
                                render: (row) => <code className="text-xs text-zinc-600">{row.path}</code>,
                            },
                            { label: 'Status', render: (row) => <StatusBadge status={row.status} /> },
                            { label: 'Author', render: (row) => row.author?.name ?? '' },
                            { label: 'Updated', render: (row) => formatDate(row.updated_at) },
                        ]}
                    />
                    <Pager meta={data.meta} onPage={setPage} />
                </>
            ) : (
                <Loading error={error} />
            )}
        </div>
    );
}

const robots = ['noindex', 'nofollow', 'noarchive', 'nosnippet', 'noimageindex'];

export function EntryEditor({ type, id }: { type: Json; id: number | null }) {
    const session = useSession();
    const { data: loaded, error } = useLoad(id ? `/entries/${id}` : null);
    const [entry, setEntry] = useState<Json>(() =>
        id
            ? null
            : {
                  post_type: type.slug,
                  title: '',
                  slug: '',
                  status: 'draft',
                  content: '',
                  excerpt: '',
                  fields: {},
                  seo: {},
                  menu_order: 0,
              },
    );
    const [groups, setGroups] = useState<Json[]>([]);
    const [analysis, setAnalysis] = useState<Json>(null);
    const { run, busy } = useAction();

    useEffect(() => {
        if (loaded) {
            setEntry(loaded.data);
            setGroups(loaded.field_groups);
            setAnalysis(loaded.seo_analysis);
        }
    }, [loaded]);

    const template = entry?.template ?? '';
    const parent = entry?.parent_id ?? '';

    useEffect(() => {
        if (!id || loaded) {
            void api('GET', `/entries/blueprint${query({ post_type: type.slug, template, parent })}`).then(
                (blueprint) => {
                    if (!id) {
                        setGroups(blueprint.field_groups);
                    }
                },
            );
        }
        // oxlint-disable-next-line react-hooks/exhaustive-deps
    }, [template, parent]);

    const seoText = entry ? JSON.stringify([entry.title, entry.slug, entry.content, entry.seo]) : '';

    useEffect(() => {
        if (!entry) {
            return;
        }

        const timer = window.setTimeout(() => {
            void api('POST', '/seo/analyze', {
                title: entry.title,
                slug: entry.slug ?? '',
                content: entry.content ?? '',
                seo: entry.seo ?? {},
            }).then(
                (scored) => setAnalysis(scored.data),
                () => {},
            );
        }, 600);

        return () => window.clearTimeout(timer);
        // oxlint-disable-next-line react-hooks/exhaustive-deps
    }, [seoText]);

    if (!entry) {
        return <Loading error={error} />;
    }

    const set = (patch: Json) => setEntry((current: Json) => ({ ...current, ...patch }));
    const seo = entry.seo ?? {};
    const setSeo = (patch: Json) => set({ seo: { ...seo, ...patch } });
    const mayPublish = allows(session, 'entries.publish');

    const save = (status?: string) =>
        run(async () => {
            const body = {
                title: entry.title,
                slug: entry.slug || undefined,
                parent_id: entry.parent_id ?? null,
                status: status ?? entry.status,
                content: entry.content,
                excerpt: entry.excerpt,
                featured_media_id: entry.featured_media_id ?? null,
                template: entry.template || null,
                menu_order: Number(entry.menu_order ?? 0),
                fields: entry.fields ?? {},
                seo,
            };

            if (id) {
                const saved = await api('PUT', `/entries/${id}`, body);
                setEntry(saved.data);
            } else {
                const created = await api('POST', '/entries', { ...body, post_type: type.slug });
                router.visit(`/admin/entries/${type.slug}/${created.data.id}`);
            }
        }, 'Saved.');

    const remove = (force: boolean) => {
        if (!force || window.confirm('Delete this entry for good?')) {
            void run(
                () => api('DELETE', `/entries/${id}${force ? '?force=true' : ''}`),
                force ? 'Deleted.' : 'Moved to the trash.',
            ).then((done) => done && router.visit(`/admin/entries/${type.slug}`));
        }
    };

    const side = groups.filter((group) => group.position === 'side');
    const main = groups.filter((group) => group.position !== 'side');
    const groupCard = (group: Json) => (
        <Card key={group.key} title={group.title}>
            <FieldSet fields={group.fields} values={entry.fields ?? {}} onChange={(fields) => set({ fields })} />
        </Card>
    );

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title={id ? `Edit ${type.singular_name.toLowerCase()}` : `New ${type.singular_name.toLowerCase()}`}
                description={id && <code className="text-xs">{entry.path}</code>}
                actions={
                    <>
                        <LinkButton href={`/admin/entries/${type.slug}`}>Back</LinkButton>
                        <Button disabled={busy} onClick={() => void save()}>
                            Save
                        </Button>
                        {mayPublish && entry.status !== 'published' && (
                            <Button variant="primary" disabled={busy} onClick={() => void save('published')}>
                                Publish
                            </Button>
                        )}
                    </>
                }
            />
            <div className="grid items-start gap-4 lg:grid-cols-[minmax(0,1fr)_20rem]">
                <div className="flex min-w-0 flex-col gap-4">
                    <Card>
                        <Input
                            className="text-lg font-semibold"
                            placeholder="Title"
                            value={entry.title}
                            onChange={(event) => set({ title: event.target.value })}
                        />
                        {main.filter((group) => group.position === 'acf_after_title').map(groupCard)}
                        <RichText tall value={entry.content ?? ''} onChange={(content) => set({ content })} />
                    </Card>
                    {main.filter((group) => group.position !== 'acf_after_title').map(groupCard)}
                    <Card title="SEO" actions={analysis && <Score score={analysis.score} />}>
                        <Labeled
                            label="SEO title"
                            hint="Leave blank to use the site's title template. Supports %title%, %sitename%, %sep%."
                        >
                            <Input
                                value={seo.title ?? ''}
                                onChange={(event) => setSeo({ title: event.target.value })}
                            />
                        </Labeled>
                        <Labeled
                            label="Meta description"
                            hint={`${(seo.description ?? '').length} characters. Aim for 80 to 160.`}
                        >
                            <Textarea
                                rows={2}
                                value={seo.description ?? ''}
                                onChange={(event) => setSeo({ description: event.target.value })}
                            />
                        </Labeled>
                        <div className="grid gap-4 sm:grid-cols-2">
                            <Labeled label="Focus keyword">
                                <Input
                                    value={seo.focus_keyword ?? ''}
                                    onChange={(event) => setSeo({ focus_keyword: event.target.value })}
                                />
                            </Labeled>
                            <Labeled label="Canonical URL">
                                <Input
                                    value={seo.canonical ?? ''}
                                    onChange={(event) => setSeo({ canonical: event.target.value })}
                                />
                            </Labeled>
                            <Labeled label="Social title">
                                <Input
                                    value={seo.og_title ?? ''}
                                    onChange={(event) => setSeo({ og_title: event.target.value })}
                                />
                            </Labeled>
                            <Labeled label="Schema type" hint="Such as Article, WebPage, Product, FAQPage.">
                                <Input
                                    value={seo.schema_type ?? ''}
                                    onChange={(event) => setSeo({ schema_type: event.target.value })}
                                />
                            </Labeled>
                        </div>
                        <Labeled label="Social description">
                            <Textarea
                                rows={2}
                                value={seo.og_description ?? ''}
                                onChange={(event) => setSeo({ og_description: event.target.value })}
                            />
                        </Labeled>
                        <Labeled label="Social image">
                            <MediaPicker value={seo.og_image} onChange={(og_image) => setSeo({ og_image })} />
                        </Labeled>
                        <Labeled label="Robots">
                            <div className="flex flex-wrap gap-x-5 gap-y-2">
                                {robots.map((directive) => (
                                    <Checkbox
                                        key={directive}
                                        label={directive}
                                        checked={(seo.robots ?? []).includes(directive)}
                                        onChange={(on) =>
                                            setSeo({
                                                robots: on
                                                    ? [...(seo.robots ?? []), directive]
                                                    : (seo.robots ?? []).filter((item: string) => item !== directive),
                                            })
                                        }
                                    />
                                ))}
                            </div>
                        </Labeled>
                        {analysis && (
                            <ul className="grid gap-1 text-sm sm:grid-cols-2">
                                {analysis.checks.map((check: Json) => (
                                    <li key={check.id} className={check.passed ? 'text-emerald-700' : 'text-zinc-600'}>
                                        {check.passed ? '✓' : '○'} {check.advice}
                                    </li>
                                ))}
                            </ul>
                        )}
                    </Card>
                </div>
                <div className="flex flex-col gap-4">
                    <Card title="Publish">
                        <Labeled label="Status">
                            <Select value={entry.status} onChange={(event) => set({ status: event.target.value })}>
                                {statuses.map((option) => (
                                    <option
                                        key={option}
                                        value={option}
                                        disabled={!mayPublish && (option === 'published' || option === 'private')}
                                    >
                                        {option}
                                    </option>
                                ))}
                            </Select>
                        </Labeled>
                        <Labeled label="Slug" hint="Leave blank to make one from the title.">
                            <Input value={entry.slug ?? ''} onChange={(event) => set({ slug: event.target.value })} />
                        </Labeled>
                        {entry.published_at && (
                            <p className="text-xs text-zinc-500">Published {formatDate(entry.published_at)}</p>
                        )}
                        {id && (
                            <div className="flex gap-2">
                                {entry.status !== 'trash' && (
                                    <Button variant="danger" onClick={() => remove(false)}>
                                        Move to trash
                                    </Button>
                                )}
                                <Button variant="danger" onClick={() => remove(true)}>
                                    Delete
                                </Button>
                            </div>
                        )}
                    </Card>
                    <Card title="Attributes">
                        {type.hierarchical && (
                            <Labeled label="Parent">
                                <EntryPicker
                                    postTypes={[type.slug]}
                                    value={entry.parent_id}
                                    onChange={(parent_id) => set({ parent_id })}
                                />
                            </Labeled>
                        )}
                        <Labeled label="Template" hint="Matched by “Page template” location rules.">
                            <Input
                                value={entry.template ?? ''}
                                onChange={(event) => set({ template: event.target.value })}
                            />
                        </Labeled>
                        <Labeled label="Order">
                            <Input
                                type="number"
                                value={entry.menu_order ?? 0}
                                onChange={(event) => set({ menu_order: event.target.value })}
                            />
                        </Labeled>
                    </Card>
                    <Card title="Featured image">
                        <MediaPicker
                            value={entry.featured_media_id}
                            onChange={(featured_media_id) => set({ featured_media_id })}
                        />
                    </Card>
                    <Card title="Excerpt">
                        <Textarea
                            rows={3}
                            value={entry.excerpt ?? ''}
                            onChange={(event) => set({ excerpt: event.target.value })}
                        />
                    </Card>
                    {side.map(groupCard)}
                </div>
            </div>
        </div>
    );
}

function Score({ score }: { score: number }) {
    return <Badge tone={score >= 80 ? 'green' : score >= 50 ? 'amber' : 'red'}>SEO score {score}/100</Badge>;
}
