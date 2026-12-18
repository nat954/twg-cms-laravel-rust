import { Head, Link, router, usePage } from '@inertiajs/react';
import { Fragment, useCallback, useEffect, useState, type ReactNode } from 'react';
import { api, type Json } from '../../admin/api';
import {
    Dashboard,
    GeneralSettings,
    MediaLibrary,
    MenuEditor,
    Menus,
    OptionValues,
    SeoSettings,
} from '../../admin/screens/content';
import { Entries, EntryEditor } from '../../admin/screens/entries';
import { FieldGroupEditor, FieldGroups } from '../../admin/screens/field_groups';
import {
    ApiKeys,
    OptionsPages,
    PostTypes,
    Redirects,
    Sites,
    Roles,
    Taxonomies,
    Terms,
    Users,
} from '../../admin/screens/resources';
import {
    allows,
    languagesOf,
    SessionContext,
    setWorkingLanguage,
    useSession,
    useWorkingLanguage,
    type Session,
} from '../../admin/session';
import { Loading, Select, ToastProvider, useAction, useLoad } from '../../admin/ui';

let remembered: Omit<Session, 'reload'> | null = null;

export default function App() {
    const [session, setSession] = useState(remembered);
    const [failure, setFailure] = useState<string | null>(null);

    const load = useCallback(() => {
        api('GET', '/me').then(
            (loaded) => {
                remembered = loaded.data;
                setSession(loaded.data);
            },
            (error: Error) => setFailure(error.message),
        );
    }, []);

    useEffect(() => {
        if (!remembered) {
            load();
        }
    }, [load]);

    if (!session) {
        return <Loading error={failure} />;
    }

    return (
        <SessionContext.Provider value={{ ...session, reload: load }}>
            <ToastProvider>
                <Shell session={{ ...session, reload: load }} />
            </ToastProvider>
        </SessionContext.Provider>
    );
}

interface NavItem {
    label: string;
    href: string;
    needs?: string;
    children?: NavItem[];
}

/** Moves to another site's admin. Shown to people who manage the install's sites. */
function SiteSwitcher({ session }: { session: Session }) {
    const { run } = useAction();

    if (session.sites.length === 0) {
        return null;
    }

    const visit = (slug: string) => {
        if (slug !== session.site.slug) {
            void run(async () => {
                window.location.assign((await api('POST', '/site-visits', { site: slug })).url);
            });
        }
    };

    return (
        <Select className="w-48" value={session.site.slug} aria-label="Site" onChange={visit}>
            <option value="">{session.site.primary ? session.general.site_name || 'First site' : 'First site'}</option>
            {session.sites.map((site) => (
                <option key={site.slug} value={site.slug}>
                    {site.name}
                </option>
            ))}
        </Select>
    );
}

/** Picks the language the admin works in, on sites with several. */
function LanguageSwitcher() {
    const languages = languagesOf(useSession());
    const working = useWorkingLanguage();

    if (languages.length === 0) {
        return null;
    }

    return (
        <Select className="w-44" value={working} aria-label="Working language" onChange={setWorkingLanguage}>
            <option value="">All languages</option>
            {languages.map((language) => (
                <option key={language.code} value={language.code}>
                    {language.name}
                </option>
            ))}
        </Select>
    );
}

function termsLink(taxonomy: { name: string; slug: string }): NavItem {
    return { label: taxonomy.name, href: `/admin/terms/${taxonomy.slug}`, needs: 'entries.view' };
}

function Shell({ session }: { session: Session }) {
    const { url, props } = usePage<{ name: string }>();
    const path = url.split('?')[0].replace(/\/+$/, '') || '/admin';
    const [open, setOpen] = useState(false);

    const sections: [string, NavItem[]][] = [
        [
            'Content',
            [
                { label: 'Dashboard', href: '/admin' },
                ...session.post_types.map((type) => ({
                    label: type.name,
                    href: `/admin/entries/${type.slug}`,
                    needs: 'entries.view',
                    children: session.taxonomies
                        .filter((taxonomy) => (taxonomy.post_types ?? []).includes(type.slug))
                        .map(termsLink),
                })),
                ...session.taxonomies
                    .filter(
                        (taxonomy) =>
                            !session.post_types.some((type) => (taxonomy.post_types ?? []).includes(type.slug)),
                    )
                    .map(termsLink),
                { label: 'Media', href: '/admin/media', needs: 'media.view' },
                { label: 'Menus', href: '/admin/menus', needs: 'menus.manage' },
                ...session.options_pages.map((page) => ({
                    label: page.menu_title || page.title,
                    href: `/admin/options/${page.slug}`,
                    needs: page.capability,
                })),
            ],
        ],
        [
            'Structure',
            [
                { label: 'Field groups', href: '/admin/field-groups', needs: 'fields.manage' },
                { label: 'Post types', href: '/admin/post-types', needs: 'post_types.manage' },
                { label: 'Taxonomies', href: '/admin/taxonomies', needs: 'post_types.manage' },
                { label: 'Options pages', href: '/admin/options-pages', needs: 'fields.manage' },
            ],
        ],
        [
            'SEO',
            [
                { label: 'SEO settings', href: '/admin/seo', needs: 'seo.manage' },
                { label: 'Redirects', href: '/admin/redirects', needs: 'seo.manage' },
            ],
        ],
        [
            'Access',
            [
                { label: 'Users', href: '/admin/users', needs: 'users.view' },
                { label: 'Roles', href: '/admin/roles', needs: 'roles.manage' },
                { label: 'API keys', href: '/admin/api-keys' },
                { label: 'Settings', href: '/admin/settings', needs: 'settings.manage' },
                ...(session.site?.manages_sites
                    ? [{ label: 'Sites', href: '/admin/sites', needs: 'sites.manage' }]
                    : []),
            ],
        ],
    ];

    const active = (href: string) =>
        href === '/admin' ? path === '/admin' : path === href || path.startsWith(`${href}/`);
    const expanded = (item: NavItem) => active(item.href) || (item.children ?? []).some((child) => active(child.href));

    return (
        <div className="min-h-screen bg-zinc-100 text-zinc-900 lg:flex">
            <Head title="Admin" />
            <aside
                className={`${open ? 'block' : 'hidden'} w-full shrink-0 bg-zinc-900 text-zinc-300 lg:block lg:min-h-screen lg:w-60`}
            >
                <div className="px-5 py-4 text-sm font-semibold text-white">
                    {session.general.site_name || props.name}
                </div>
                <nav className="flex flex-col gap-5 px-3 pb-6">
                    {sections.map(([heading, items]) => {
                        const visible = items.filter((item) => !item.needs || allows(session, item.needs));

                        return (
                            visible.length > 0 && (
                                <div key={heading}>
                                    <p className="px-2 pb-1 text-[11px] font-semibold tracking-wider text-zinc-500 uppercase">
                                        {heading}
                                    </p>
                                    {visible.map((item) => (
                                        <Fragment key={item.href}>
                                            <Link
                                                href={item.href}
                                                onClick={() => setOpen(false)}
                                                className={`block rounded-md px-2 py-1.5 text-sm ${active(item.href) ? 'bg-emerald-700 text-white' : 'hover:bg-zinc-800 hover:text-white'}`}
                                            >
                                                {item.label}
                                            </Link>
                                            {expanded(item) && (item.children ?? []).length > 0 && (
                                                <div className="my-1 ml-3 flex flex-col border-l border-zinc-700 pl-2">
                                                    {(item.children ?? []).map((child) => (
                                                        <Link
                                                            key={child.href}
                                                            href={child.href}
                                                            onClick={() => setOpen(false)}
                                                            className={`block rounded-md px-2 py-1 text-[13px] ${active(child.href) ? 'bg-emerald-700 text-white' : 'text-zinc-400 hover:bg-zinc-800 hover:text-white'}`}
                                                        >
                                                            {child.label}
                                                        </Link>
                                                    ))}
                                                </div>
                                            )}
                                        </Fragment>
                                    ))}
                                </div>
                            )
                        );
                    })}
                </nav>
            </aside>
            <div className="min-w-0 flex-1">
                <header className="flex items-center justify-between gap-3 border-b border-zinc-200 bg-white px-4 py-2.5">
                    <button
                        type="button"
                        className="rounded-md border border-zinc-300 px-2.5 py-1 text-sm lg:hidden"
                        onClick={() => setOpen(!open)}
                    >
                        Menu
                    </button>
                    <div className="ml-auto flex items-center gap-2">
                        <SiteSwitcher session={session} />
                        <LanguageSwitcher />
                    </div>
                    <span className="text-sm text-zinc-600">{session.user.name}</span>
                    <button
                        type="button"
                        className="rounded-md border border-zinc-300 px-2.5 py-1 text-sm hover:bg-zinc-50"
                        onClick={() => {
                            remembered = null;
                            router.post('/admin/logout');
                        }}
                    >
                        Sign out
                    </button>
                </header>
                <main className="mx-auto max-w-6xl p-4 sm:p-6">
                    <Screen key={path} path={path} session={session} />
                </main>
            </div>
        </div>
    );
}

function Screen({ path, session }: { path: string; session: Session }): ReactNode {
    const [section, first, second] = path.replace(/^\/admin\/?/, '').split('/');

    switch (section) {
        case '':
            return <Dashboard />;
        case 'entries': {
            const type = session.post_types.find((candidate) => candidate.slug === first);

            if (!type) {
                return <NotFound />;
            }

            return second ? (
                <EntryEditor type={type} id={second === 'new' ? null : Number(second)} />
            ) : (
                <Entries type={type} />
            );
        }
        case 'media':
            return <MediaLibrary />;
        case 'menus':
            return first ? <MenuEditor slug={first === 'new' ? null : first} /> : <Menus />;
        case 'options':
            return <OptionValues slug={first} />;
        case 'field-groups':
            return first ? <FieldGroupEditor id={first === 'new' ? null : Number(first)} /> : <FieldGroups />;
        case 'post-types':
            return <PostTypes />;
        case 'taxonomies':
            return <Taxonomies />;
        case 'terms': {
            const taxonomy = session.taxonomies.find((candidate) => candidate.slug === first);

            return taxonomy ? <Terms taxonomy={taxonomy} /> : <NotFound />;
        }
        case 'options-pages':
            return <OptionsPages />;
        case 'seo':
            return <SeoSettings />;
        case 'sites':
            return session.site?.manages_sites ? <Sites /> : <NotFound />;
        case 'redirects':
            return <Redirects />;
        case 'users':
            return <WithRoles render={(roles) => <Users roles={roles} />} />;
        case 'roles':
            return <Roles />;
        case 'api-keys':
            return <ApiKeys />;
        case 'settings':
            return <WithRoles render={(roles) => <GeneralSettings roles={roles} />} />;
        default:
            return <NotFound />;
    }
}

function WithRoles({ render }: { render: (roles: Json[]) => ReactNode }) {
    const { data, error } = useLoad('/roles');

    return data ? render(data.data) : <Loading error={error} />;
}

function NotFound() {
    return <p className="p-8 text-center text-sm text-zinc-500">This screen does not exist.</p>;
}
