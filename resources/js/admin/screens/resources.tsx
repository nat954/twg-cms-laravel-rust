import { Link } from '@inertiajs/react';
import { useState } from 'react';
import { api, type Json } from '../api';
import { allows, languagesOf, useSession, useWorkingLanguage } from '../session';
import { Badge, Button, Card, confirmAction, formatDate, Loading, useAction, useLoad } from '../ui';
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
                { label: 'Name', render: (row) => <span className="font-medium">{row.name}</span> },
                { label: 'Slug', render: (row) => <code className="text-xs">{row.slug}</code> },
                {
                    label: 'URL base',
                    render: (row) => (
                        <code className="text-xs">/{row.slug === 'page' ? '' : (row.rewrite_slug ?? row.slug)}</code>
                    ),
                },
                { label: 'API', render: (row) => <code className="text-xs">/api/v1/entries/{row.slug}</code> },
            ]}
            fields={[
                { name: 'name', label: 'Plural name', required: true },
                { name: 'singular_name', label: 'Singular name', required: true },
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
                { name: 'hierarchical', label: 'Hierarchical (entries can have parents)', kind: 'checkbox' },
                { name: 'has_archive', label: 'Has an archive', kind: 'checkbox', initial: true },
                {
                    name: 'is_public',
                    label: 'Public (served by the content API and sitemap)',
                    kind: 'checkbox',
                    initial: true,
                },
                { name: 'menu_position', label: 'Menu position', kind: 'number', initial: 20 },
            ]}
            toBody={(values) => ({ ...values, menu_position: values.menu_position ?? 0 })}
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
                { label: 'Slug', render: (row) => <code className="text-xs">{row.slug}</code> },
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
                { name: 'show_in_api', label: 'Show in the content API', kind: 'checkbox', initial: true },
                { name: 'menu_position', label: 'Menu position', kind: 'number', initial: 0 },
            ]}
            toBody={(values) => ({ ...values, menu_position: values.menu_position ?? 0 })}
        />
    );
}

/** The other websites this install serves. Shown on the first site only. */
export function Sites() {
    const { run } = useAction();
    const [version, setVersion] = useState(0);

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
                { label: 'Name', render: (row) => <span className="font-medium">{row.name}</span> },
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
                { name: 'admin_name', label: 'Administrator name', onlyNew: true, required: true },
                { name: 'admin_email', label: 'Administrator email', onlyNew: true, required: true },
                {
                    name: 'admin_password',
                    label: 'Administrator password',
                    kind: 'password',
                    onlyNew: true,
                    required: true,
                    hint: 'At least 12 characters.',
                },
                { name: 'active', label: 'Active', kind: 'checkbox', initial: true },
            ]}
            toBody={(values) => ({
                ...values,
                slug: values.slug || undefined,
                frontend_url: values.frontend_url || null,
                domains: (Array.isArray(values.domains) ? values.domains : String(values.domains ?? '').split(/[\n,]/))
                    .map((domain: string) => domain.trim())
                    .filter(Boolean),
            })}
        />
    );
}

export function Redirects() {
    return (
        <Crud
            title="Redirects"
            path="/seo/redirects"
            searchable
            columns={[
                { label: 'From', render: (row) => <code className="text-xs">{row.source}</code> },
                { label: 'To', render: (row) => <code className="text-xs">{row.destination}</code> },
                { label: 'Type', render: (row) => <Badge>{row.status_code}</Badge> },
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
                        { value: '451', label: '451 Unavailable for legal reasons' },
                    ],
                },
                { name: 'is_regex', label: 'Source is a regular expression', kind: 'checkbox' },
                { name: 'active', label: 'Active', kind: 'checkbox', initial: true },
            ]}
            toBody={(values) => ({ ...values, status_code: Number(values.status_code ?? 301) })}
        />
    );
}

export function Users({ roles }: { roles: Json[] }) {
    const session = useSession();
    const manage = allows(session, 'users.manage');
    const roleOptions = roles.map((role) => ({ value: role.slug, label: role.name }));

    return (
        <Crud
            title="Users"
            path="/users"
            searchable
            canEdit={manage}
            canDelete={(row) => manage && row.id !== session.user.id}
            columns={[
                { label: 'Name', render: (row) => <span className="font-medium">{row.name}</span> },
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
                { label: 'Role', render: (row) => <span className="font-medium">{row.name}</span> },
                { label: 'Slug', render: (row) => <code className="text-xs">{row.slug}</code> },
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
            description="Keys for your frontend and build pipeline. Send one as an Authorization: Bearer header."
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
                { label: 'Name', render: (row) => <span className="font-medium">{row.name}</span> },
                { label: 'Kind', render: (row) => <Badge>{row.kind === 'key' ? 'API key' : 'Login'}</Badge> },
                { label: 'Abilities', render: (row) => <code className="text-xs">{row.abilities.join(', ')}</code> },
                { label: 'Last used', render: (row) => formatDate(row.last_used_at) || 'Never' },
                { label: 'Expires', render: (row) => formatDate(row.expires_at) || 'Never' },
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
                        { value: 'content:read', label: 'Read published content' },
                        { value: 'content:preview', label: 'Preview drafts' },
                        { value: 'admin', label: 'Use the management API' },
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
                { label: 'Name', render: (row) => <span className="font-medium">{row.name}</span> },
                { label: 'Slug', render: (row) => <code className="text-xs">{row.slug}</code> },
                { label: 'Used by', render: (row) => row.post_types.join(', ') },
                { label: 'API', render: (row) => <code className="text-xs">/api/v1/terms/{row.slug}</code> },
            ]}
            fields={[
                { name: 'name', label: 'Plural name', required: true },
                { name: 'singular_name', label: 'Singular name', required: true },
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
                    hint: 'Term archives live under /{base}/{term}. Defaults to the slug.',
                },
                {
                    name: 'post_types',
                    label: 'Post types',
                    kind: 'checks',
                    options: session.post_types.map((type) => ({ value: type.slug, label: type.name })),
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
                { name: 'menu_position', label: 'Menu position', kind: 'number', initial: 10 },
            ]}
            toBody={(values) => ({ ...values, menu_position: values.menu_position ?? 0 })}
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
            onSaved={all.reload}
            columns={[
                { label: 'Name', render: (row) => <span className="font-medium">{row.name}</span> },
                { label: 'Slug', render: (row) => <code className="text-xs">{row.slug}</code> },
                ...(taxonomy.hierarchical
                    ? [{ label: 'Parent', render: (row: Json) => (row.parent_id ? name(row.parent_id) : '') }]
                    : []),
                ...(languages.length > 0
                    ? [{ label: 'Language', render: (row: Json) => row.language ?? languages[0].code }]
                    : []),
                { label: 'Entries', render: (row) => row.count },
            ]}
            fields={[
                { name: 'name', label: 'Name', required: true },
                { name: 'slug', label: 'Slug', hint: 'Leave blank to make one from the name.' },
                ...(taxonomy.hierarchical
                    ? [
                          {
                              name: 'parent_id',
                              label: 'Parent',
                              kind: 'select' as const,
                              options: all.data.data.map((term: Json) => ({
                                  value: String(term.id),
                                  label: term.name,
                              })),
                          },
                      ]
                    : []),
                { name: 'description', label: 'Description', kind: 'textarea' },
                ...(languages.length > 0
                    ? [
                          {
                              name: 'language',
                              label: 'Language',
                              kind: 'select' as const,
                              initial: working || languages[0].code,
                              options: languages.map((language) => ({ value: language.code, label: language.name })),
                          },
                          {
                              name: 'translation_of',
                              label: 'Translation of',
                              hint: 'Pick the term this one translates. Leave blank to keep its current links.',
                              kind: 'select' as const,
                              options: all.data.data.map((term: Json) => ({
                                  value: String(term.id),
                                  label: `${term.name} (${term.language ?? languages[0].code})`,
                              })),
                          },
                      ]
                    : []),
            ]}
            toBody={(values, editing) => ({
                ...values,
                taxonomy: taxonomy.slug,
                language: values.language || undefined,
                translation_of: values.translation_of ? Number(values.translation_of) : undefined,
                slug: values.slug && values.slug !== editing?.slug ? values.slug : (editing?.slug ?? values.slug),
                parent_id: values.parent_id ? Number(values.parent_id) : null,
                fields: values.fields ?? editing?.fields ?? {},
            })}
        />
    );
}
