import { Link } from '@inertiajs/react';
import { useState } from 'react';
import type { Json } from '../api';
import { allows, useSession } from '../session';
import { Button, LinkButton } from '../ui';

interface Step {
    key: string;
    title: string;
    description: string;
    href: string;
    action: string;
    needs: string;
    optional?: boolean;
}

/** The order someone building a new site works through it: its shape, then its content, then going live. */
const phases: [string, Step[]][] = [
    [
        'Lay the foundations',
        [
            {
                key: 'named',
                title: 'Name the site',
                description:
                    'Set its name, tagline and language. Turn on languages or several sites here if it needs them.',
                href: '/admin/settings',
                action: 'Open settings',
                needs: 'settings.manage',
            },
            {
                key: 'content_types',
                title: 'Add post types and taxonomies',
                description:
                    'Pages and posts come built in. Add types such as Services or Team, and the taxonomies that sort them.',
                href: '/admin/post-types',
                action: 'Open post types',
                needs: 'post_types.manage',
                optional: true,
            },
            {
                key: 'field_groups',
                title: 'Build the field groups',
                description: 'Every page and post is made of custom fields. Create a group and choose where it shows.',
                href: '/admin/field-groups/new',
                action: 'Add a field group',
                needs: 'fields.manage',
            },
        ],
    ],
    [
        'Add the content',
        [
            {
                key: 'pages',
                title: 'Create the first pages',
                description: 'Start with the home page and the pages the navigation will link to.',
                href: '/admin/entries/page/new',
                action: 'Add a page',
                needs: 'entries.create',
            },
            {
                key: 'front_page',
                title: 'Choose the front page',
                description: 'Pick the page the site’s home address shows.',
                href: '/admin/settings',
                action: 'Choose it',
                needs: 'settings.manage',
            },
            {
                key: 'menus',
                title: 'Build the navigation',
                description: 'Make the main and footer menus and put them in their locations.',
                href: '/admin/menus/new',
                action: 'Add a menu',
                needs: 'menus.manage',
            },
            {
                key: 'seo',
                title: 'Set the SEO defaults',
                description: 'Title templates, the social image and how the site appears in Google.',
                href: '/admin/seo',
                action: 'Open SEO settings',
                needs: 'seo.manage',
            },
        ],
    ],
    [
        'Go live',
        [
            {
                key: 'api_keys',
                title: 'Connect the front end',
                description: 'Create an API key for the website that reads this content.',
                href: '/admin/api-keys',
                action: 'Create a key',
                needs: 'settings.manage',
            },
            {
                key: 'team',
                title: 'Invite the team',
                description: 'Add the people who will edit the site, with the role that fits each.',
                href: '/admin/users',
                action: 'Add people',
                needs: 'users.manage',
                optional: true,
            },
            {
                key: 'environments',
                title: 'Add a staging copy',
                description: 'Test changes on a copy of the site and push them live when they are ready.',
                href: '/admin/environments',
                action: 'Add an environment',
                needs: 'environments.manage',
                optional: true,
            },
        ],
    ],
];

function remembered(key: string): string[] {
    try {
        return JSON.parse(localStorage.getItem(key) ?? '[]');
    } catch {
        return [];
    }
}

function Tick({ done }: { done: boolean }) {
    return done ? (
        <span className="flex size-5 shrink-0 items-center justify-center rounded-full bg-emerald-600 text-white">
            <svg
                viewBox="0 0 20 20"
                className="size-3"
                fill="none"
                stroke="currentColor"
                strokeWidth="2.5"
                aria-hidden="true"
            >
                <path d="m5 10.5 3 3 7-7" strokeLinecap="round" strokeLinejoin="round" />
            </svg>
        </span>
    ) : (
        <span className="size-5 shrink-0 rounded-full border-2 border-zinc-300" aria-hidden="true" />
    );
}

/**
 * Walks the people who build a site through setting it up, in order, and
 * leaves once everything is done. Each browser remembers skipped steps and
 * whether the guide is folded away.
 */
export function SetupGuide({ setup }: { setup: Json }) {
    const session = useSession();
    const storage = `twg-setup:${session.site.slug}`;
    const [skipped, setSkipped] = useState(() => remembered(`${storage}:skipped`));
    const [folded, setFolded] = useState(() => localStorage.getItem(`${storage}:folded`) === '1');

    if (session.site.environment || !allows(session, 'settings.manage')) {
        return null;
    }

    const visible = phases
        .map(([heading, steps]): [string, Step[]] => [heading, steps.filter((step) => allows(session, step.needs))])
        .filter(([, steps]) => steps.length > 0);
    const steps = visible.flatMap(([, list]) => list);
    const done = (step: Step) => Boolean(setup?.[step.key]) || skipped.includes(step.key);
    const finished = steps.filter(done).length;
    const next = steps.find((step) => !done(step));

    if (!next) {
        return null;
    }

    const fold = (value: boolean) => {
        localStorage.setItem(`${storage}:folded`, value ? '1' : '0');
        setFolded(value);
    };
    const skip = (step: Step) => {
        const list = [...skipped, step.key];
        localStorage.setItem(`${storage}:skipped`, JSON.stringify(list));
        setSkipped(list);
    };

    const progress = (
        <div className="hidden h-1.5 w-32 overflow-hidden rounded-full bg-zinc-200 sm:block" aria-hidden="true">
            <div
                className="h-full rounded-full bg-emerald-600"
                style={{ width: `${(finished / steps.length) * 100}%` }}
            />
        </div>
    );

    if (folded) {
        return (
            <div className="flex flex-wrap items-center gap-3 rounded-xl border border-zinc-200 bg-white px-4 py-3 text-sm shadow-xs">
                <span className="font-medium text-zinc-900">Set up your site</span>
                {progress}
                <span className="text-zinc-500">
                    {finished} of {steps.length} done. Next: {next.title.toLowerCase()}.
                </span>
                <button
                    type="button"
                    className="ml-auto cursor-pointer font-medium text-emerald-700 hover:underline"
                    onClick={() => fold(false)}
                >
                    Show the guide
                </button>
            </div>
        );
    }

    return (
        <section className="rounded-xl border border-emerald-200 bg-white shadow-xs">
            <header className="flex flex-wrap items-center gap-3 border-b border-zinc-100 px-5 py-4">
                <div className="min-w-0 flex-1">
                    <h2 className="text-base font-semibold text-zinc-900">Set up your site</h2>
                    <p className="text-sm text-zinc-500">
                        {finished} of {steps.length} done. Work down the list, or jump to any step.
                    </p>
                </div>
                {progress}
                <Button onClick={() => fold(true)}>Hide</Button>
            </header>
            <div className="grid gap-6 p-5 lg:grid-cols-3">
                {visible.map(([heading, list], index) => (
                    <div key={heading} className="flex flex-col gap-1">
                        <p className="pb-1 text-[11px] font-semibold tracking-wider text-zinc-500 uppercase">
                            {index + 1}. {heading}
                        </p>
                        {list.map((step) =>
                            step === next ? (
                                <div
                                    key={step.key}
                                    className="flex flex-col gap-2 rounded-lg bg-emerald-50 p-3 ring-1 ring-emerald-200"
                                >
                                    <div className="flex items-center gap-2.5">
                                        <Tick done={false} />
                                        <span className="text-sm font-semibold text-zinc-900">{step.title}</span>
                                    </div>
                                    <p className="text-sm text-zinc-600">{step.description}</p>
                                    <div className="flex items-center gap-3">
                                        <LinkButton href={step.href} variant="primary">
                                            {step.action}
                                        </LinkButton>
                                        {step.optional && (
                                            <button
                                                type="button"
                                                className="cursor-pointer text-sm text-zinc-500 hover:text-zinc-800"
                                                onClick={() => skip(step)}
                                            >
                                                Skip
                                            </button>
                                        )}
                                    </div>
                                </div>
                            ) : (
                                <Link
                                    key={step.key}
                                    href={step.href}
                                    className="flex items-center gap-2.5 rounded-lg px-3 py-2 text-sm hover:bg-zinc-50"
                                >
                                    <Tick done={done(step)} />
                                    <span className={done(step) ? 'text-zinc-400 line-through' : 'text-zinc-800'}>
                                        {step.title}
                                    </span>
                                    {step.optional && !done(step) && (
                                        <span className="ml-auto text-xs text-zinc-400">Optional</span>
                                    )}
                                </Link>
                            ),
                        )}
                    </div>
                ))}
            </div>
        </section>
    );
}
