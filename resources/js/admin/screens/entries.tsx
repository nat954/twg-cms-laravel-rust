import { Link, router } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import { api, query, type Json } from '../api';
import { EntryPicker, FieldSet, MediaPicker, RichText } from '../fields';
import { allows, languagesOf, useSession, useWorkingLanguage } from '../session';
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
    confirmAction,
} from '../ui';

const statuses = ['draft', 'pending', 'scheduled', 'published', 'private', 'trash'];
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
    const language = useWorkingLanguage();
    const languages = languagesOf(useSession());
    const { data, error } = useLoad(`/entries${query({ post_type: type.slug, page, search, status, language })}`);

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
                    onChange={(value) => {
                        setStatus(value);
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
                            ...(languages.length > 0
                                ? [{ label: 'Language', render: (row: Json) => <Badge>{row.language}</Badge> }]
                                : []),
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
    const [terms, setTerms] = useState<Record<string, number[]>>({});
    const [saves, setSaves] = useState(0);
    const { run, busy } = useAction();
    const languages = languagesOf(session);
    const working = useWorkingLanguage();
    const language: string = entry?.language || working || languages[0]?.code || '';
    const translations: Json[] = loaded?.translations ?? [];

    useEffect(() => {
        if (loaded) {
            setEntry(loaded.data);
            setTerms(loaded.terms ?? {});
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
    const taxonomies = session.taxonomies.filter((taxonomy) => taxonomy.post_types.includes(type.slug));
    const inFuture = entry.published_at && new Date(entry.published_at) > new Date();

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
                terms,
                published_at: entry.published_at ?? null,
                ...(languages.length > 0 ? { language } : {}),
            };

            if (id) {
                const saved = await api('PUT', `/entries/${id}`, body);
                setEntry(saved.data);
                setSaves((count) => count + 1);
            } else {
                const created = await api('POST', '/entries', { ...body, post_type: type.slug });
                router.visit(`/admin/entries/${type.slug}/${created.data.id}`);
            }
        }, 'Saved.');

    const translate = (code: string) =>
        run(async () => {
            const created = await api('POST', '/entries', {
                post_type: type.slug,
                title: entry.title,
                content: entry.content,
                excerpt: entry.excerpt,
                featured_media_id: entry.featured_media_id ?? null,
                template: entry.template || null,
                menu_order: Number(entry.menu_order ?? 0),
                fields: entry.fields ?? {},
                language: code,
                translation_of: id,
            });
            router.visit(`/admin/entries/${type.slug}/${created.data.id}`);
        }, 'Translation started as a draft.');

    const remove = async (force: boolean) => {
        const agreed =
            !force ||
            (await confirmAction({
                title: 'Delete this entry for good?',
                message: 'Its content, custom fields and revisions are removed. This cannot be undone.',
                confirmLabel: 'Delete',
                danger: true,
            }));

        if (agreed) {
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
                        {mayPublish && entry.status !== 'published' && !(inFuture && entry.status === 'scheduled') && (
                            <Button variant="primary" disabled={busy} onClick={() => void save('published')}>
                                {inFuture ? 'Schedule' : 'Publish'}
                            </Button>
                        )}
                    </>
                }
            />
            <div className="grid items-start gap-4 lg:grid-cols-[minmax(0,1fr)_20rem]">
                <div className="flex min-w-0 flex-col gap-4">
                    <Card>
                        <Labeled label={`${type.singular_name} name`}>
                            <Input
                                className="text-lg font-semibold"
                                aria-label={`${type.singular_name} name`}
                                placeholder={`Name this ${type.singular_name.toLowerCase()}`}
                                value={entry.title}
                                onChange={(event) => set({ title: event.target.value })}
                            />
                        </Labeled>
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
                            <Select value={entry.status} onChange={(value) => set({ status: value })}>
                                {statuses.map((option) => (
                                    <option
                                        key={option}
                                        value={option}
                                        disabled={!mayPublish && ['published', 'private', 'scheduled'].includes(option)}
                                    >
                                        {option}
                                    </option>
                                ))}
                            </Select>
                        </Labeled>
                        <Labeled label="Slug" hint="Leave blank to make one from the name.">
                            <Input value={entry.slug ?? ''} onChange={(event) => set({ slug: event.target.value })} />
                        </Labeled>
                        <Labeled
                            label="Publish on"
                            hint={
                                inFuture
                                    ? `Goes live ${formatDate(entry.published_at)}.`
                                    : 'Set a future date and time to schedule. Leave blank to publish right away.'
                            }
                        >
                            <Input
                                type="datetime-local"
                                value={localDateTime(entry.published_at)}
                                onChange={(event) =>
                                    set({
                                        published_at: event.target.value
                                            ? new Date(event.target.value).toISOString()
                                            : null,
                                    })
                                }
                            />
                        </Labeled>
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
                    {taxonomies.map((taxonomy) => (
                        <Card key={taxonomy.slug} title={taxonomy.name}>
                            <TermPicker
                                taxonomy={taxonomy}
                                chosen={terms[taxonomy.slug] ?? []}
                                onChange={(ids) => setTerms({ ...terms, [taxonomy.slug]: ids })}
                            />
                        </Card>
                    ))}
                    {languages.length > 0 && (
                        <Card title="Language">
                            <Labeled label="This entry is in">
                                <Select value={language} onChange={(value) => set({ language: value })}>
                                    {languages.map((option) => (
                                        <option
                                            key={option.code}
                                            value={option.code}
                                            disabled={translations.some((other) => other.language === option.code)}
                                        >
                                            {option.name}
                                        </option>
                                    ))}
                                </Select>
                            </Labeled>
                            {id ? (
                                <ul className="flex flex-col gap-2">
                                    {languages
                                        .filter((option) => option.code !== language)
                                        .map((option) => {
                                            const translation = translations.find(
                                                (other) => other.language === option.code,
                                            );

                                            return (
                                                <li
                                                    key={option.code}
                                                    className="flex items-center justify-between gap-2 text-sm"
                                                >
                                                    <span className="min-w-0">
                                                        <span className="font-medium">{option.name}</span>
                                                        {translation && (
                                                            <span className="block truncate text-xs text-zinc-500">
                                                                {translation.title} ({translation.status})
                                                            </span>
                                                        )}
                                                    </span>
                                                    {translation ? (
                                                        <LinkButton
                                                            href={`/admin/entries/${type.slug}/${translation.id}`}
                                                        >
                                                            Edit
                                                        </LinkButton>
                                                    ) : (
                                                        <Button
                                                            disabled={busy}
                                                            onClick={() => void translate(option.code)}
                                                        >
                                                            Translate
                                                        </Button>
                                                    )}
                                                </li>
                                            );
                                        })}
                                </ul>
                            ) : (
                                <p className="text-xs text-zinc-500">Save this entry to add translations.</p>
                            )}
                        </Card>
                    )}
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
                    {id && <Revisions key={saves} entryId={id} onRestored={(restored) => setEntry(restored)} />}
                </div>
            </div>
        </div>
    );
}

function Score({ score }: { score: number }) {
    return <Badge tone={score >= 80 ? 'green' : score >= 50 ? 'amber' : 'red'}>SEO score {score}/100</Badge>;
}

/** An ISO time as the value a `datetime-local` input expects, in the browser's time zone. */
function localDateTime(value?: string | null): string {
    if (!value) {
        return '';
    }

    const date = new Date(value);

    return new Date(date.getTime() - date.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
}

function TermPicker({
    taxonomy,
    chosen,
    onChange,
}: {
    taxonomy: Json;
    chosen: number[];
    onChange: (ids: number[]) => void;
}) {
    const session = useSession();
    const { data, error, reload } = useLoad(`/terms?taxonomy=${taxonomy.slug}&per_page=200`);
    const [name, setName] = useState('');
    const { run, busy } = useAction();

    if (!data) {
        return <Loading error={error} />;
    }

    const all: Json[] = data.data;
    const depth = (term: Json): number => {
        const parent = all.find((candidate) => candidate.id === term.parent_id);

        return parent && parent.id !== term.id ? Math.min(depth(parent) + 1, 5) : 0;
    };
    const trail = (term: Json): string => {
        const parent = all.find((candidate) => candidate.id === term.parent_id);

        return parent && parent.id !== term.id ? `${trail(parent)} ${term.name}` : term.name;
    };
    const ordered = [...all].sort((left, right) => trail(left).localeCompare(trail(right)));

    const add = () =>
        run(async () => {
            const created = await api('POST', '/terms', { taxonomy: taxonomy.slug, name });
            onChange([...chosen, created.data.id]);
            setName('');
            reload();
        });

    return (
        <>
            <div className="flex max-h-56 flex-col gap-2 overflow-y-auto">
                {ordered.map((term) => (
                    <div key={term.id} style={{ paddingInlineStart: `${depth(term)}rem` }}>
                        <Checkbox
                            label={term.name}
                            checked={chosen.includes(term.id)}
                            onChange={(on) =>
                                onChange(on ? [...chosen, term.id] : chosen.filter((item) => item !== term.id))
                            }
                        />
                    </div>
                ))}
                {all.length === 0 && <p className="text-sm text-zinc-500">None yet.</p>}
            </div>
            {allows(session, 'terms.manage') && (
                <div className="flex gap-2">
                    <Input
                        placeholder={`New ${taxonomy.singular_name.toLowerCase()}`}
                        value={name}
                        onChange={(event) => setName(event.target.value)}
                    />
                    <Button disabled={busy || !name.trim()} onClick={() => void add()}>
                        Add
                    </Button>
                </div>
            )}
        </>
    );
}

function Revisions({ entryId, onRestored }: { entryId: number; onRestored: (entry: Json) => void }) {
    const { data, reload } = useLoad(`/entries/${entryId}/revisions`);
    const { run, busy } = useAction();

    if (!data || data.data.length < 2) {
        return null;
    }

    const restore = async (revision: Json) => {
        const agreed = await confirmAction({
            title: 'Restore this version?',
            message: `The entry goes back to how it was on ${formatDate(revision.created_at)}. The current version stays in the list.`,
            confirmLabel: 'Restore',
        });

        if (agreed) {
            void run(async () => {
                onRestored((await api('POST', `/revisions/${revision.id}/restoration`)).data);
                reload();
            }, 'Restored.');
        }
    };

    return (
        <Card title="Revisions">
            <ul className="flex max-h-72 flex-col gap-2 overflow-y-auto text-sm">
                {data.data.map((revision: Json, index: number) => (
                    <li key={revision.id} className="flex items-center justify-between gap-2">
                        <span className="min-w-0">
                            <span className="block truncate">{formatDate(revision.created_at)}</span>
                            <span className="block truncate text-xs text-zinc-500">{revision.author ?? 'Unknown'}</span>
                        </span>
                        {index === 0 ? (
                            <Badge>Current</Badge>
                        ) : (
                            <Button disabled={busy} onClick={() => restore(revision)}>
                                Restore
                            </Button>
                        )}
                    </li>
                ))}
            </ul>
        </Card>
    );
}
