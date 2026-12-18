import { Link, router } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import { api, type Json } from '../api';
import { FieldSet } from '../fields';
import { allows, languagesOf, useSession, useWorkingLanguage } from '../session';
import {
    Badge,
    Button,
    Card,
    confirmAction,
    formatDate,
    Input,
    Labeled,
    LinkButton,
    Loading,
    PageHeader,
    Select,
    Textarea,
    useAction,
    useLoad,
} from '../ui';
import { Crud } from './crud';

export function PostTypes() {
    const session = useSession();

    return (
        <Crud
            title="Post types"
            description="Each post type gets its own menu item, editor, and API endpoint."
            path="/post-types"
            idKey="slug"
            onSaved={session.reload}
            canDelete={(row) => !row.is_system}
            columns={[
                {
                    label: 'Name',
                    render: (row) => <span className="font-medium">{row.name}</span>,
                },
                {
                    label: 'Slug',
                    render: (row) => <code className="text-xs">{row.slug}</code>,
                },
                {
                    label: 'URL base',
                    render: (row) => (
                        <code className="text-xs">/{row.slug === 'page' ? '' : (row.rewrite_slug ?? row.slug)}</code>
                    ),
                },
                {
                    label: 'API',
                    render: (row) => <code className="text-xs">/api/v1/entries/{row.slug}</code>,
                },
            ]}
            fields={[
                { name: 'name', label: 'Plural name', required: true },
                {
                    name: 'singular_name',
                    label: 'Singular name',
                    required: true,
                },
                {
                    name: 'slug',
                    label: 'Slug',
                    required: true,
                    onlyNew: true,
                    hint: 'Lowercase letters, numbers, dashes. Cannot change later.',
                },
                {
                    name: 'rewrite_slug',
                    label: 'URL base',
                    hint: 'Entries live under /{base}/{slug}. Defaults to the slug.',
                },
                { name: 'description', label: 'Description', kind: 'textarea' },
                {
                    name: 'hierarchical',
                    label: 'Hierarchical (entries can have parents)',
                    kind: 'checkbox',
                },
                {
                    name: 'has_archive',
                    label: 'Has an archive',
                    kind: 'checkbox',
                    initial: true,
                },
                {
                    name: 'is_public',
                    label: 'Public (served by the content API and sitemap)',
                    kind: 'checkbox',
                    initial: true,
                },
                {
                    name: 'menu_position',
                    label: 'Menu position',
                    kind: 'number',
                    initial: 20,
                },
            ]}
            toBody={(values) => ({
                ...values,
                menu_position: values.menu_position ?? 0,
            })}
        />
    );
}

export function OptionsPages() {
    const session = useSession();

    return (
        <Crud
            title="Options pages"
            description="Site-wide settings screens. Attach fields with an “Options page” location rule."
            path="/options-pages"
            idKey="slug"
            onSaved={session.reload}
            columns={[
                {
                    label: 'Title',
                    render: (row) => (
                        <Link
                            href={`/admin/options/${row.slug}`}
                            className="font-medium text-emerald-800 hover:underline"
                        >
                            {row.title}
                        </Link>
                    ),
                },
                {
                    label: 'Slug',
                    render: (row) => <code className="text-xs">{row.slug}</code>,
                },
                {
                    label: 'API',
                    render: (row) =>
                        row.show_in_api ? (
                            <code className="text-xs">/api/v1/options/{row.slug}</code>
                        ) : (
                            <Badge>Hidden</Badge>
                        ),
                },
            ]}
            fields={[
                { name: 'title', label: 'Title', required: true },
                { name: 'slug', label: 'Slug', required: true, onlyNew: true },
                { name: 'menu_title', label: 'Menu title' },
                {
                    name: 'show_in_api',
                    label: 'Show in the content API',
                    kind: 'checkbox',
                    initial: true,
                },
                {
                    name: 'menu_position',
                    label: 'Menu position',
                    kind: 'number',
                    initial: 0,
                },
            ]}
            toBody={(values) => ({
                ...values,
                menu_position: values.menu_position ?? 0,
            })}
        />
    );
}

/** The other websites this install serves. Shown on the first site only. */
export function Sites() {
    const { run } = useAction();
    const [version, setVersion] = useState(0);
    const templates = useLoad('/site-templates');

    const remove = async (site: Json) => {
        const agreed = await confirmAction({
            title: `Delete ${site.name}?`,
            message:
                'This deletes the site with all of its content, users, settings and uploaded files. It cannot be undone.',
            typed: site.slug,
            confirmLabel: 'Delete site',
            danger: true,
        });

        if (agreed) {
            void run(() => api('DELETE', `/sites/${site.slug}?confirm=${site.slug}`), 'Site deleted.').then(() =>
                setVersion((current) => current + 1),
            );
        }
    };

    return (
        <Crud
            key={version}
            title="Sites"
            description="Each site has its own content, users, settings and API keys, and is reached on its own domains. This site answers every other domain."
            path="/sites"
            idKey="slug"
            newLabel="Add site"
            canDelete={() => false}
            columns={[
                {
                    label: 'Name',
                    render: (row) => <span className="font-medium">{row.name}</span>,
                },
                {
                    label: 'Domains',
                    render: (row) => (
                        <div className="flex flex-col">
                            {row.domains.map((domain: string) => (
                                <a
                                    key={domain}
                                    href={`https://${domain}/admin`}
                                    target="_blank"
                                    rel="noreferrer"
                                    className="text-emerald-800 hover:underline"
                                >
                                    {domain}
                                </a>
                            ))}
                        </div>
                    ),
                },
                {
                    label: 'Status',
                    render: (row) => (row.active ? <Badge tone="green">Active</Badge> : <Badge>Off</Badge>),
                },
                {
                    label: '',
                    className: 'w-px text-right',
                    render: (row) => (
                        <Button variant="ghost" onClick={() => remove(row)}>
                            Delete
                        </Button>
                    ),
                },
            ]}
            fields={[
                { name: 'name', label: 'Name', required: true },
                {
                    name: 'slug',
                    label: 'Slug',
                    onlyNew: true,
                    hint: 'Lowercase letters, numbers and underscores. Leave blank to make one from the name. It cannot change later.',
                },
                {
                    name: 'domains',
                    label: 'Domains',
                    kind: 'textarea',
                    required: true,
                    hint: 'One per line, without https://. The admin and API for this site answer on these.',
                },
                {
                    name: 'frontend_url',
                    label: 'Frontend URL',
                    hint: 'Where the public website lives. Defaults to the first domain.',
                },
                {
                    name: 'admin_name',
                    label: 'Administrator name',
                    onlyNew: true,
                    required: true,
                },
                {
                    name: 'admin_email',
                    label: 'Administrator email',
                    onlyNew: true,
                    required: true,
                },
                {
                    name: 'admin_password',
                    label: 'Administrator password',
                    kind: 'password',
                    onlyNew: true,
                    required: true,
                    hint: 'At least 12 characters.',
                },
                {
                    name: 'template',
                    label: 'Start from a template',
                    kind: 'select',
                    onlyNew: true,
                    options: (templates.data?.data ?? []).map((template: Json) => ({
                        value: template.slug,
                        label: template.name,
                    })),
                    hint: 'Creates the template’s post types, fields, options, forms, menus and pages. Leave blank for an empty site.',
                },
                {
                    name: 'active',
                    label: 'Active',
                    kind: 'checkbox',
                    initial: true,
                },
            ]}
            toBody={(values) => ({
                ...values,
                slug: values.slug || undefined,
                template: values.template || undefined,
                frontend_url: values.frontend_url || null,
                domains: (Array.isArray(values.domains) ? values.domains : String(values.domains ?? '').split(/[\n,]/))
                    .map((domain: string) => domain.trim())
                    .filter(Boolean),
            })}
        />
    );
}

export function SiteTemplates() {
    const session = useSession();
    const { run, busy } = useAction();
    const { data, error } = useLoad('/site-templates');
    const [applied, setApplied] = useState<Record<string, Json>>({});

    if (!data) {
        return <Loading error={error} />;
    }

    const apply = async (template: Json) => {
        const agreed = await confirmAction({
            title: `Apply ${template.name}?`,
            message:
                'This adds the template’s post types, field groups, options pages, forms, menus, pages and settings to this site. Anything the site already has with the same name or address is left as it is.',
            confirmLabel: 'Apply template',
        });

        if (!agreed) {
            return;
        }

        void run(async () => {
            const response = await api('POST', `/site-templates/${template.slug}/applications`);
            setApplied((current) => ({
                ...current,
                [template.slug]: response.data,
            }));
            session.reload();
        }, 'Template applied.');
    };

    return (
        <div className="flex flex-col gap-6">
            <PageHeader
                title="Site templates"
                description="A template is a whole starting point for a site: its structure, fields, globals, forms, menus, SEO and pages with content. Pick one when adding a site, or apply it here."
            />
            {data.data.map((template: Json) => (
                <Card
                    key={template.slug}
                    title={template.name}
                    actions={
                        <Button onClick={() => apply(template)} disabled={busy}>
                            Apply to this site
                        </Button>
                    }
                >
                    <p className="text-sm text-zinc-600">{template.description}</p>
                    <dl className="grid gap-4 text-sm sm:grid-cols-2 lg:grid-cols-4">
                        <Summary
                            label="Content"
                            items={template.post_types.map((type: Json) => `${type.count} ${type.name.toLowerCase()}`)}
                        />
                        <Summary
                            label="Structure"
                            items={[
                                `${template.field_groups} field groups`,
                                `${template.taxonomies} ${template.taxonomies === 1 ? 'taxonomy' : 'taxonomies'}`,
                            ]}
                        />
                        <Summary label="Globals" items={template.options_pages} />
                        <Summary label="Forms and menus" items={[...template.forms, ...template.menus]} />
                    </dl>
                    {applied[template.slug] && (
                        <p className="rounded-lg bg-emerald-50 px-3 py-2 text-sm text-emerald-800">
                            Added {describeApplied(applied[template.slug])}.
                        </p>
                    )}
                </Card>
            ))}
        </div>
    );
}

function Summary({ label, items }: { label: string; items: string[] }) {
    return (
        <div>
            <dt className="text-xs font-semibold tracking-wide text-zinc-500 uppercase">{label}</dt>
            <dd className="mt-1 flex flex-col gap-0.5 text-zinc-800">
                {items.map((item) => (
                    <span key={item}>{item}</span>
                ))}
            </dd>
        </div>
    );
}

function describeApplied(applied: Json): string {
    const parts = Object.entries(applied as Record<string, number>)
        .filter(([, count]) => count > 0)
        .map(([kind, count]) => `${count} ${kind.replace('_', ' ')}`);

    return parts.length > 0 ? parts.join(', ') : 'nothing new, the site already had everything';
}

export function Redirects() {
    return (
        <Crud
            title="Redirects"
            path="/seo/redirects"
            searchable
            columns={[
                {
                    label: 'From',
                    render: (row) => <code className="text-xs">{row.source}</code>,
                },
                {
                    label: 'To',
                    render: (row) => <code className="text-xs">{row.destination}</code>,
                },
                {
                    label: 'Type',
                    render: (row) => <Badge>{row.status_code}</Badge>,
                },
                { label: 'Hits', render: (row) => row.hits },
                {
                    label: 'Status',
                    render: (row) => (row.active ? <Badge tone="green">Active</Badge> : <Badge>Off</Badge>),
                },
            ]}
            fields={[
                {
                    name: 'source',
                    label: 'From',
                    required: true,
                    hint: 'A path such as /old-page, or a pattern when “regular expression” is on.',
                },
                {
                    name: 'destination',
                    label: 'To',
                    required: true,
                    hint: 'A path or full URL. Patterns may use $1, $2…',
                },
                {
                    name: 'status_code',
                    label: 'Type',
                    kind: 'select',
                    initial: 301,
                    options: [
                        { value: '301', label: '301 Moved permanently' },
                        { value: '302', label: '302 Found (temporary)' },
                        { value: '307', label: '307 Temporary redirect' },
                        { value: '308', label: '308 Permanent redirect' },
                        { value: '410', label: '410 Content deleted' },
                        {
                            value: '451',
                            label: '451 Unavailable for legal reasons',
                        },
                    ],
                },
                {
                    name: 'is_regex',
                    label: 'Source is a regular expression',
                    kind: 'checkbox',
                },
                {
                    name: 'active',
                    label: 'Active',
                    kind: 'checkbox',
                    initial: true,
                },
            ]}
            toBody={(values) => ({
                ...values,
                status_code: Number(values.status_code ?? 301),
            })}
        />
    );
}

export function Users({ roles }: { roles: Json[] }) {
    const session = useSession();
    const manage = allows(session, 'users.manage');
    const roleOptions = roles.map((role) => ({
        value: role.slug,
        label: role.name,
    }));

    return (
        <Crud
            title="Users"
            path="/users"
            searchable
            canEdit={manage}
            canDelete={(row) => manage && row.id !== session.user.id}
            columns={[
                {
                    label: 'Name',
                    render: (row) => <span className="font-medium">{row.name}</span>,
                },
                { label: 'Email', render: (row) => row.email },
                {
                    label: 'Role',
                    render: (row) => <Badge>{roles.find((role) => role.slug === row.role)?.name ?? row.role}</Badge>,
                },
                {
                    label: 'Status',
                    render: (row) =>
                        row.status === 'active' ? (
                            <Badge tone="green">Active</Badge>
                        ) : (
                            <Badge tone="red">Suspended</Badge>
                        ),
                },
            ]}
            fields={[
                { name: 'name', label: 'Name', required: true },
                { name: 'email', label: 'Email', required: true },
                {
                    name: 'password',
                    label: 'Password',
                    kind: 'password',
                    hint: 'Leave blank to keep the current password.',
                },
                {
                    name: 'role',
                    label: 'Role',
                    kind: 'select',
                    options: roleOptions,
                    initial: 'subscriber',
                    required: true,
                },
                {
                    name: 'status',
                    label: 'Status',
                    kind: 'select',
                    initial: 'active',
                    options: [
                        { value: 'active', label: 'Active' },
                        { value: 'suspended', label: 'Suspended' },
                    ],
                },
            ]}
            toBody={(values, editing) => {
                const body = { ...values, fields: editing?.fields ?? {} };

                if (!body.password) {
                    delete body.password;
                }

                return body;
            }}
        />
    );
}

export function Roles() {
    const session = useSession();

    return (
        <Crud
            title="Roles"
            description="A role is a named set of capabilities. Users have one role."
            path="/roles"
            idKey="slug"
            canDelete={(row) => !row.is_system}
            canEdit={(row) => row.slug !== 'administrator'}
            columns={[
                {
                    label: 'Role',
                    render: (row) => <span className="font-medium">{row.name}</span>,
                },
                {
                    label: 'Slug',
                    render: (row) => <code className="text-xs">{row.slug}</code>,
                },
                {
                    label: 'Capabilities',
                    render: (row) =>
                        row.capabilities.includes('*')
                            ? 'Everything'
                            : `${row.capabilities.length} of ${session.all_capabilities.length}`,
                },
            ]}
            fields={[
                { name: 'name', label: 'Name', required: true },
                { name: 'slug', label: 'Slug', required: true, onlyNew: true },
                { name: 'description', label: 'Description' },
                {
                    name: 'capabilities',
                    label: 'Capabilities',
                    kind: 'checks',
                    options: session.all_capabilities.map((capability) => ({
                        value: capability.name,
                        label: capability.description,
                    })),
                },
            ]}
        />
    );
}

export function ApiKeys() {
    const [issued, setIssued] = useState<string | null>(null);

    return (
        <Crud
            title="API keys"
            description="Keys for your frontend, your build pipeline, and AI tools you connect over MCP. Send one as an Authorization: Bearer header."
            path="/tokens"
            canEdit={false}
            newLabel="Create key"
            onSaved={(response) => setIssued(response.token)}
            extra={
                issued && (
                    <Card title="Copy your new key now. It will not be shown again.">
                        <code className="rounded bg-zinc-100 p-3 text-sm break-all select-all">{issued}</code>
                    </Card>
                )
            }
            columns={[
                {
                    label: 'Name',
                    render: (row) => <span className="font-medium">{row.name}</span>,
                },
                {
                    label: 'Kind',
                    render: (row) => <Badge>{row.kind === 'key' ? 'API key' : 'Login'}</Badge>,
                },
                {
                    label: 'Abilities',
                    render: (row) => <code className="text-xs">{row.abilities.join(', ')}</code>,
                },
                {
                    label: 'Last used',
                    render: (row) => formatDate(row.last_used_at) || 'Never',
                },
                {
                    label: 'Expires',
                    render: (row) => formatDate(row.expires_at) || 'Never',
                },
            ]}
            fields={[
                {
                    name: 'name',
                    label: 'Name',
                    required: true,
                    hint: 'Where this key is used, such as “Next.js frontend”.',
                },
                {
                    name: 'abilities',
                    label: 'Abilities',
                    kind: 'checks',
                    initial: ['content:read'],
                    options: [
                        {
                            value: 'content:read',
                            label: 'Read published content',
                        },
                        { value: 'content:preview', label: 'Preview drafts' },
                        { value: 'admin', label: 'Use the management API' },
                        { value: 'mcp', label: 'Connect AI tools over MCP' },
                    ],
                },
                {
                    name: 'expires_in_days',
                    label: 'Expires after (days)',
                    kind: 'number',
                    hint: 'Leave blank for a key that never expires.',
                },
            ]}
        />
    );
}

export function Taxonomies() {
    const session = useSession();

    return (
        <Crud
            title="Taxonomies"
            description="Ways of grouping entries, such as categories and tags. Each gets its own terms screen and API endpoint."
            path="/taxonomies"
            idKey="slug"
            onSaved={session.reload}
            canDelete={(row) => !row.is_system}
            columns={[
                {
                    label: 'Name',
                    render: (row) => <span className="font-medium">{row.name}</span>,
                },
                {
                    label: 'Slug',
                    render: (row) => <code className="text-xs">{row.slug}</code>,
                },
                {
                    label: 'Used by',
                    render: (row) => row.post_types.join(', '),
                },
                {
                    label: 'Term pages',
                    render: (row) =>
                        row.is_public && row.has_pages ? (
                            <code className="text-xs">{row.permalink || `/${row.slug}/{term}`}</code>
                        ) : (
                            <Badge>No pages</Badge>
                        ),
                },
                {
                    label: 'API',
                    render: (row) => <code className="text-xs">/api/v1/terms/{row.slug}</code>,
                },
            ]}
            fields={[
                { name: 'name', label: 'Plural name', required: true },
                {
                    name: 'singular_name',
                    label: 'Singular name',
                    required: true,
                },
                {
                    name: 'slug',
                    label: 'Slug',
                    required: true,
                    onlyNew: true,
                    hint: 'Lowercase letters, numbers, dashes. Cannot change later.',
                },
                {
                    name: 'has_pages',
                    label: 'Terms have their own public page',
                    kind: 'checkbox',
                    initial: true,
                },
                {
                    name: 'permalink',
                    label: 'Permalink',
                    hint: 'Where a term page lives. Use {term} for the term and {parents} for the terms above it, such as /topics/{parents}/{term}, or /{term} for no prefix. Leave empty for /{slug}/{term}.',
                },
                {
                    name: 'post_types',
                    label: 'Post types',
                    kind: 'checks',
                    options: session.post_types.map((type) => ({
                        value: type.slug,
                        label: type.name,
                    })),
                },
                {
                    name: 'hierarchical',
                    label: 'Hierarchical (terms can have parents, like categories)',
                    kind: 'checkbox',
                },
                {
                    name: 'is_public',
                    label: 'Public (served by the content API and sitemap)',
                    kind: 'checkbox',
                    initial: true,
                },
                {
                    name: 'menu_position',
                    label: 'Menu position',
                    kind: 'number',
                    initial: 10,
                },
            ]}
            toBody={(values) => ({
                ...values,
                menu_position: values.menu_position ?? 0,
            })}
        />
    );
}

export function Terms({ taxonomy }: { taxonomy: Json }) {
    const session = useSession();
    const manage = allows(session, 'terms.manage');
    const all = useLoad(`/terms?taxonomy=${taxonomy.slug}&per_page=200`);
    const working = useWorkingLanguage();

    if (!all.data) {
        return <Loading error={all.error} />;
    }

    const name = (id: number) => all.data.data.find((term: Json) => term.id === id)?.name ?? '';
    const languages = languagesOf(session);

    return (
        <Crud
            title={taxonomy.name}
            description={taxonomy.description}
            key={working}
            path="/terms"
            params={{ taxonomy: taxonomy.slug, language: working }}
            searchable
            canEdit={manage}
            canDelete={() => manage}
            newLabel={`Add ${taxonomy.singular_name.toLowerCase()}`}
            newHref={`/admin/terms/${taxonomy.slug}/new`}
            editHref={(row) => `/admin/terms/${taxonomy.slug}/${row.id}`}
            columns={[
                {
                    label: 'Name',
                    render: (row) =>
                        manage ? (
                            <Link
                                href={`/admin/terms/${taxonomy.slug}/${row.id}`}
                                className="font-medium text-emerald-800 hover:underline"
                            >
                                {row.name}
                            </Link>
                        ) : (
                            <span className="font-medium">{row.name}</span>
                        ),
                },
                {
                    label: 'Slug',
                    render: (row) => <code className="text-xs">{row.slug}</code>,
                },
                ...(taxonomy.hierarchical
                    ? [
                          {
                              label: 'Parent',
                              render: (row: Json) => (row.parent_id ? name(row.parent_id) : ''),
                          },
                      ]
                    : []),
                ...(languages.length > 0
                    ? [
                          {
                              label: 'Language',
                              render: (row: Json) => row.language ?? languages[0].code,
                          },
                      ]
                    : []),
                { label: 'Entries', render: (row) => row.count },
            ]}
            fields={[]}
        />
    );
}

/** A term's own page: its details beside the custom field groups that target its taxonomy. */
export function TermEditor({ taxonomy, id }: { taxonomy: Json; id: number | null }) {
    const session = useSession();
    const all = useLoad(`/terms?taxonomy=${taxonomy.slug}&per_page=200`);
    const loaded = useLoad(id ? `/terms/${id}` : null);
    const working = useWorkingLanguage();
    const languages = languagesOf(session);
    const [term, setTerm] = useState<Json>(() =>
        id
            ? null
            : {
                  name: '',
                  slug: '',
                  description: '',
                  parent_id: null,
                  fields: {},
                  language: working || null,
              },
    );
    const { run, busy } = useAction();
    const singular = taxonomy.singular_name.toLowerCase();
    const list = `/admin/terms/${taxonomy.slug}`;

    useEffect(() => {
        if (loaded.data) {
            setTerm({
                ...loaded.data.data,
                fields: loaded.data.data.fields ?? {},
            });
        }
    }, [loaded.data]);

    if (!all.data || !term) {
        return <Loading error={all.error ?? loaded.error} />;
    }

    const set = (changes: Json) => setTerm({ ...term, ...changes });
    const others = all.data.data.filter((other: Json) => other.id !== term.id);
    const groups: Json[] = loaded.data?.field_groups ?? all.data.field_groups ?? [];
    const defaultLanguage = languages[0]?.code ?? '';

    const save = () =>
        void run(async () => {
            const body = {
                taxonomy: taxonomy.slug,
                name: term.name,
                slug: term.slug || undefined,
                description: term.description,
                parent_id: term.parent_id ? Number(term.parent_id) : null,
                fields: term.fields,
                language: term.language || undefined,
                translation_of: term.translation_of ? Number(term.translation_of) : undefined,
            };

            if (id) {
                setTerm({
                    ...(await api('PUT', `/terms/${id}`, body)).data,
                    translation_of: undefined,
                });
                loaded.reload();
            } else {
                router.visit(`${list}/${(await api('POST', '/terms', body)).data.id}`);
            }
        }, 'Saved.');

    const remove = async () => {
        const agreed = await confirmAction({
            title: `Delete ${term.name}?`,
            message: `The ${singular} is removed from every entry filed under it. This cannot be undone.`,
            confirmLabel: 'Delete',
            danger: true,
        });

        if (agreed) {
            void run(() => api('DELETE', `/terms/${id}`), 'Deleted.').then(() => router.visit(list));
        }
    };

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title={id ? `Edit ${singular}` : `Add ${singular}`}
                description={loaded.data?.path ?? undefined}
                actions={
                    <>
                        <LinkButton href={list}>Back</LinkButton>
                        <Button variant="primary" disabled={busy} onClick={save}>
                            Save
                        </Button>
                    </>
                }
            />
            <div className="grid items-start gap-4 lg:grid-cols-[minmax(0,1fr)_20rem]">
                <div className="flex min-w-0 flex-col gap-4">
                    <Card>
                        <Labeled label="Name" required>
                            <Input value={term.name ?? ''} onChange={(event) => set({ name: event.target.value })} />
                        </Labeled>
                        <Labeled label="Description">
                            <Textarea
                                rows={4}
                                value={term.description ?? ''}
                                onChange={(event) => set({ description: event.target.value })}
                            />
                        </Labeled>
                    </Card>
                    {groups.map((group) => (
                        <Card key={group.key} title={group.title}>
                            <FieldSet
                                fields={group.fields}
                                values={term.fields}
                                onChange={(fields) => set({ fields })}
                            />
                        </Card>
                    ))}
                    {groups.length === 0 && (
                        <Card>
                            <p className="text-sm text-zinc-600">
                                No custom fields yet. To add some, create a field group with the location rule “Taxonomy
                                is equal to {taxonomy.slug}”.
                            </p>
                        </Card>
                    )}
                </div>
                <div className="flex flex-col gap-4">
                    <Card title="Details">
                        <Labeled label="Slug" hint="Leave blank to make one from the name.">
                            <Input value={term.slug ?? ''} onChange={(event) => set({ slug: event.target.value })} />
                        </Labeled>
                        {taxonomy.hierarchical && (
                            <Labeled label="Parent">
                                <Select
                                    value={term.parent_id ? String(term.parent_id) : ''}
                                    onChange={(value) => set({ parent_id: value || null })}
                                >
                                    <option value="">None</option>
                                    {others.map((other: Json) => (
                                        <option key={other.id} value={String(other.id)}>
                                            {other.name}
                                        </option>
                                    ))}
                                </Select>
                            </Labeled>
                        )}
                        {id && <p className="text-xs text-zinc-500">Updated {formatDate(term.updated_at)}</p>}
                    </Card>
                    {languages.length > 0 && (
                        <Card title="Language">
                            <Labeled label="This term is in">
                                <Select
                                    value={term.language ?? defaultLanguage}
                                    onChange={(value) => set({ language: value })}
                                >
                                    {languages.map((language) => (
                                        <option key={language.code} value={language.code}>
                                            {language.name}
                                        </option>
                                    ))}
                                </Select>
                            </Labeled>
                            <Labeled
                                label="Translation of"
                                hint="Pick the term this one translates. Leave blank to keep its current links."
                            >
                                <Select
                                    value={term.translation_of ? String(term.translation_of) : ''}
                                    onChange={(value) =>
                                        set({
                                            translation_of: value || undefined,
                                        })
                                    }
                                >
                                    <option value="">None</option>
                                    {others.map((other: Json) => (
                                        <option key={other.id} value={String(other.id)}>
                                            {other.name} ({other.language ?? defaultLanguage})
                                        </option>
                                    ))}
                                </Select>
                            </Labeled>
                        </Card>
                    )}
                    {id && (
                        <Button variant="danger" disabled={busy} onClick={remove}>
                            Delete {singular}
                        </Button>
                    )}
                </div>
            </div>
        </div>
    );
}
