import { Head, Link, router, usePage } from '@inertiajs/react';
import { Fragment, useCallback, useEffect, useState, type ReactNode } from 'react';
import { api, type Json } from '../../admin/api';
import { AssistantDrawer, AssistantSettings, Glyph } from '../../admin/screens/assistant';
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
    SiteTemplates,
    Roles,
    Taxonomies,
    TermEditor,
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
        return (
            <div className="mx-auto max-w-3xl p-8">
                <Loading error={failure} />
            </div>
        );
    }

    return (
        <SessionContext.Provider value={{ ...session, reload: load }}>
            <ToastProvider>
                <Shell session={{ ...session, reload: load }} />
            </ToastProvider>
        </SessionContext.Provider>
    );
}

const icons = {
    home: 'M3 10.5 10 4l7 6.5M5 9v7h4v-4h2v4h4V9',
    page: 'M6 3h6l3 3v11H6zM12 3v3h3M8.5 10h4M8.5 13h4',
    tag: 'M3.5 3.5h6l7 7-6 6-7-7zM7 7h.01',
    image: 'M3.5 4.5h13v11h-13zM3.5 13l3.5-3.5 3 3 2-2 4.5 4M12.5 8h.01',
    menu: 'M4 6h12M4 10h12M4 14h8',
    sliders: 'M4 6h7M14 6h2M4 14h2M9 14h7M12.5 4.5v3M7.5 12.5v3',
    fields: 'M3.5 4.5h13v4h-13zM3.5 11.5h13v4h-13z',
    cube: 'm10 3 6 3.5v7L10 17l-6-3.5v-7zM4 6.5l6 3.5 6-3.5M10 10v7',
    search: 'M9 14.5A5.5 5.5 0 1 0 9 3.5a5.5 5.5 0 0 0 0 11zM13 13l3.5 3.5',
    redirect: 'M4 7h10l-3-3M16 13H6l3 3',
    users: 'M7.5 9.5a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM2.5 16.5c0-2.5 2-4.5 5-4.5s5 2 5 4.5M13 9.5a2.5 2.5 0 1 0 0-5M14.5 12.2c1.8.5 3 2 3 4.3',
    shield: 'M10 3 4.5 5v4.5c0 3.5 2.3 6 5.5 7.5 3.2-1.5 5.5-4 5.5-7.5V5zM7.5 10l2 2 3-3.5',
    key: 'M12.5 11.5a4 4 0 1 0-3.8-2.8L3.5 14v2.5H6V15h1.5v-1.5H9l1.2-1.2c.7.2 1.5.3 2.3.2zM13.5 7h.01',
    cog: 'M10 12.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM10 3v2M10 15v2M3 10h2M15 10h2M5 5l1.4 1.4M13.6 13.6 15 15M5 15l1.4-1.4M13.6 6.4 15 5',
    spark: 'M10 3v3M10 14v3M3 10h3M14 10h3M5.5 5.5l2 2M12.5 12.5l2 2M14.5 5.5l-2 2M7.5 12.5l-2 2',
    layers: 'm10 3 7 3.5-7 3.5-7-3.5zM3 10l7 3.5 7-3.5M3 13.5 10 17l7-3.5',
    globe: 'M10 17a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM3 10h14M10 3c2 2 3 4.5 3 7s-1 5-3 7c-2-2-3-4.5-3-7s1-5 3-7z',
} as const;

function Icon({ name }: { name: keyof typeof icons }) {
    return (
        <svg
            viewBox="0 0 20 20"
            className="size-4 shrink-0"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
            aria-hidden="true"
        >
            <path d={icons[name]} />
        </svg>
    );
}

interface NavItem {
    label: string;
    href: string;
    icon?: keyof typeof icons;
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
    return {
        label: taxonomy.name,
        href: `/admin/terms/${taxonomy.slug}`,
        icon: 'tag',
        needs: 'entries.view',
    };
}

function Shell({ session }: { session: Session }) {
    const { url, props } = usePage<{ name: string }>();
    const path = url.split('?')[0].replace(/\/+$/, '') || '/admin';
    const [open, setOpen] = useState(false);
    const [assisting, setAssisting] = useState(false);
    // The dashboard has the assistant on it, so the drawer is for every other screen.
    const offersAssistant = allows(session, 'agent.use') && path !== '/admin';

    const sections: [string, NavItem[]][] = [
        [
            'Content',
            [
                { label: 'Dashboard', href: '/admin', icon: 'home' },
                ...session.post_types.map((type) => ({
                    label: type.name,
                    href: `/admin/entries/${type.slug}`,
                    icon: 'page' as const,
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
                {
                    label: 'Media',
                    href: '/admin/media',
                    icon: 'image',
                    needs: 'media.view',
                },
                {
                    label: 'Menus',
                    href: '/admin/menus',
                    icon: 'menu',
                    needs: 'menus.manage',
                },
                ...session.options_pages.map((page) => ({
                    label: page.menu_title || page.title,
                    href: `/admin/options/${page.slug}`,
                    icon: 'sliders' as const,
                    needs: page.capability,
                })),
            ],
        ],
        [
            'Structure',
            [
                {
                    label: 'Field groups',
                    href: '/admin/field-groups',
                    icon: 'fields',
                    needs: 'fields.manage',
                },
                {
                    label: 'Post types',
                    href: '/admin/post-types',
                    icon: 'cube',
                    needs: 'post_types.manage',
                },
                {
                    label: 'Taxonomies',
                    href: '/admin/taxonomies',
                    icon: 'tag',
                    needs: 'post_types.manage',
                },
                {
                    label: 'Options pages',
                    href: '/admin/options-pages',
                    icon: 'sliders',
                    needs: 'fields.manage',
                },
                {
                    label: 'Site templates',
                    href: '/admin/site-templates',
                    icon: 'layers',
                    needs: 'settings.manage',
                },
            ],
        ],
        [
            'SEO',
            [
                {
                    label: 'SEO settings',
                    href: '/admin/seo',
                    icon: 'search',
                    needs: 'seo.manage',
                },
                {
                    label: 'Redirects',
                    href: '/admin/redirects',
                    icon: 'redirect',
                    needs: 'seo.manage',
                },
            ],
        ],
        [
            'Access',
            [
                {
                    label: 'Users',
                    href: '/admin/users',
                    icon: 'users',
                    needs: 'users.view',
                },
                {
                    label: 'Roles',
                    href: '/admin/roles',
                    icon: 'shield',
                    needs: 'roles.manage',
                },
                { label: 'API keys', href: '/admin/api-keys', icon: 'key' },
                {
                    label: 'Settings',
                    href: '/admin/settings',
                    icon: 'cog',
                    needs: 'settings.manage',
                },
                {
                    label: 'AI assistant',
                    href: '/admin/assistant',
                    icon: 'spark',
                    needs: 'settings.manage',
                },
                ...(session.site?.manages_sites
                    ? [
                          {
                              label: 'Sites',
                              href: '/admin/sites',
                              icon: 'globe' as const,
                              needs: 'sites.manage',
                          },
                      ]
                    : []),
            ],
        ],
    ];

    const active = (href: string) =>
        href === '/admin' ? path === '/admin' : path === href || path.startsWith(`${href}/`);
    const expanded = (item: NavItem) => active(item.href) || (item.children ?? []).some((child) => active(child.href));

    const siteName = session.general.site_name || props.name;
    const initials = (name: string) =>
        name
            .split(/\s+/)
            .slice(0, 2)
            .map((word) => word.charAt(0).toUpperCase())
            .join('');

    return (
        <div className="min-h-screen bg-zinc-50 text-zinc-900 lg:flex">
            <Head title="Admin" />
            <aside
                className={`${open ? 'flex' : 'hidden'} w-full shrink-0 flex-col bg-zinc-950 text-zinc-400 lg:sticky lg:top-0 lg:flex lg:h-screen lg:w-64`}
            >
                <Link href="/admin" className="flex items-center gap-3 px-5 py-4">
                    <span className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-emerald-600 text-sm font-bold text-white shadow-sm">
                        {initials(siteName) || 'T'}
                    </span>
                    <span className="min-w-0">
                        <span className="block truncate text-sm font-semibold text-white">{siteName}</span>
                        <span className="block text-xs text-zinc-500">Content manager</span>
                    </span>
                </Link>
                <nav className="flex min-h-0 flex-1 flex-col gap-6 overflow-y-auto px-3 pt-2 pb-6">
                    {sections.map(([heading, items]) => {
                        const visible = items.filter((item) => !item.needs || allows(session, item.needs));

                        return (
                            visible.length > 0 && (
                                <div key={heading} className="flex flex-col gap-0.5">
                                    <p className="px-2.5 pb-1.5 text-[11px] font-semibold tracking-wider text-zinc-600 uppercase">
                                        {heading}
                                    </p>
                                    {visible.map((item) => (
                                        <Fragment key={item.href}>
                                            <Link
                                                href={item.href}
                                                onClick={() => setOpen(false)}
                                                aria-current={active(item.href) ? 'page' : undefined}
                                                className={`flex items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-sm transition-colors ${active(item.href) ? 'bg-white/10 font-medium text-white' : 'hover:bg-white/5 hover:text-white'}`}
                                            >
                                                <span
                                                    className={active(item.href) ? 'text-emerald-400' : 'text-zinc-500'}
                                                >
                                                    <Icon name={item.icon ?? 'page'} />
                                                </span>
                                                <span className="truncate">{item.label}</span>
                                            </Link>
                                            {expanded(item) && (item.children ?? []).length > 0 && (
                                                <div className="my-1 ml-4.5 flex flex-col gap-0.5 border-l border-zinc-800 pl-3">
                                                    {(item.children ?? []).map((child) => (
                                                        <Link
                                                            key={child.href}
                                                            href={child.href}
                                                            onClick={() => setOpen(false)}
                                                            aria-current={active(child.href) ? 'page' : undefined}
                                                            className={`block truncate rounded-lg px-2.5 py-1 text-[13px] transition-colors ${active(child.href) ? 'bg-white/10 font-medium text-white' : 'hover:bg-white/5 hover:text-white'}`}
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
                <div className="flex items-center gap-3 border-t border-white/10 px-4 py-3">
                    <span className="flex size-8 shrink-0 items-center justify-center rounded-full bg-zinc-800 text-xs font-semibold text-zinc-200">
                        {initials(session.user.name)}
                    </span>
                    <span className="min-w-0 flex-1">
                        <span className="block truncate text-sm font-medium text-zinc-100">{session.user.name}</span>
                        <span className="block truncate text-xs text-zinc-500">{session.user.email}</span>
                    </span>
                    <button
                        type="button"
                        title="Sign out"
                        aria-label="Sign out"
                        className="cursor-pointer rounded-lg p-1.5 text-zinc-500 transition-colors hover:bg-white/10 hover:text-white"
                        onClick={() => {
                            remembered = null;
                            router.post('/admin/logout');
                        }}
                    >
                        <svg
                            viewBox="0 0 20 20"
                            className="size-4"
                            fill="none"
                            stroke="currentColor"
                            strokeWidth="1.6"
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            aria-hidden="true"
                        >
                            <path d="M8 4H4.5v12H8M12.5 6.5 16 10l-3.5 3.5M16 10H8" />
                        </svg>
                    </button>
                </div>
            </aside>
            <div className="min-w-0 flex-1">
                <header className="sticky top-0 z-20 flex min-h-14 items-center gap-3 border-b border-zinc-200 bg-white/85 px-4 py-2 backdrop-blur sm:px-6">
                    <button
                        type="button"
                        aria-label="Menu"
                        className="cursor-pointer rounded-lg border border-zinc-300 p-2 text-zinc-700 hover:bg-zinc-50 lg:hidden"
                        onClick={() => setOpen(!open)}
                    >
                        <Icon name="menu" />
                    </button>
                    <div className="ml-auto flex items-center gap-2">
                        <SiteSwitcher session={session} />
                        <LanguageSwitcher />
                        {offersAssistant && (
                            <button
                                type="button"
                                aria-expanded={assisting}
                                className="flex cursor-pointer items-center gap-1.5 rounded-lg bg-emerald-700 px-3 py-2 text-sm font-medium text-white shadow-xs transition hover:bg-emerald-800"
                                onClick={() => setAssisting(!assisting)}
                            >
                                <Glyph name="spark" />
                                Assistant
                            </button>
                        )}
                    </div>
                </header>
                <main className="animate-rise-in mx-auto max-w-6xl p-4 sm:p-8" key={path}>
                    <Screen path={path} session={session} />
                </main>
            </div>
            {offersAssistant && assisting && <AssistantDrawer onClose={() => setAssisting(false)} />}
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

            if (!taxonomy) {
                return <NotFound />;
            }

            return second ? (
                <TermEditor taxonomy={taxonomy} id={second === 'new' ? null : Number(second)} />
            ) : (
                <Terms taxonomy={taxonomy} />
            );
        }
        case 'options-pages':
            return <OptionsPages />;
        case 'seo':
            return <SeoSettings />;
        case 'sites':
            return session.site?.manages_sites ? <Sites /> : <NotFound />;
        case 'site-templates':
            return allows(session, 'settings.manage') ? <SiteTemplates /> : <NotFound />;
        case 'redirects':
            return <Redirects />;
        case 'users':
            return <WithRoles render={(roles) => <Users roles={roles} />} />;
        case 'roles':
            return <Roles />;
        case 'api-keys':
            return <ApiKeys />;
        case 'assistant':
            return allows(session, 'settings.manage') ? <AssistantSettings /> : <NotFound />;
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
    return (
        <div className="flex flex-col items-center gap-2 py-20 text-center">
            <p className="text-5xl font-semibold tracking-tight text-zinc-300">404</p>
            <p className="text-sm text-zinc-500">This screen does not exist.</p>
            <Link href="/admin" className="text-sm font-medium text-emerald-700 hover:underline">
                Back to the dashboard
            </Link>
        </div>
    );
}
