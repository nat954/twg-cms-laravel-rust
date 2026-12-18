import { useState, type ReactNode } from 'react';
import { api, type Json } from '../api';
import { MediaPicker } from '../fields';
import { TemplateInput } from '../templates';
import { Badge, Button, Card, Checkbox, Input, Labeled, Textarea, useAction } from '../ui';

const robots = ['noindex', 'nofollow', 'noarchive', 'nosnippet', 'noimageindex'];
const platforms = ['Facebook', 'X', 'LinkedIn', 'WhatsApp', 'Slack'] as const;

type Platform = (typeof platforms)[number];

/** The SEO card of an editor: search and social previews, the fields behind them, and AI suggestions. */
export function SeoPanel({
    seo,
    onChange,
    analysis,
    preview,
    source,
}: {
    seo: Json;
    onChange: (patch: Json) => void;
    analysis: Json;
    preview: Json;
    /** The content AI suggestions are written from. */
    source: () => Json;
}) {
    const [tab, setTab] = useState<'search' | 'social'>('search');
    const [overriding, setOverriding] = useState(Boolean(seo.canonical));
    const { run, busy } = useAction();

    const generate = () =>
        run(async () => {
            const suggested = await api('POST', '/seo/suggestions', source());

            onChange(Object.fromEntries(Object.entries(suggested.data).filter(([, value]) => value !== null)));
        }, 'SEO filled in. Review it before you save.');

    return (
        <Card
            title="SEO"
            actions={
                <>
                    {analysis && <Score score={analysis.score} />}
                    <Button disabled={busy} onClick={() => void generate()}>
                        <Sparkle />
                        {busy ? 'Writing…' : 'Generate with AI'}
                    </Button>
                </>
            }
        >
            <Tabs
                value={tab}
                onChange={setTab}
                options={[
                    ['search', 'Search'],
                    ['social', 'Social sharing'],
                ]}
            />
            {tab === 'search' ? (
                <>
                    {preview && <SearchPreview preview={preview} />}
                    <Labeled
                        label="SEO title"
                        hint="Leave blank to use the site's title template. Variables such as %title%, %sep% and %sitename% work here."
                    >
                        <TemplateInput value={seo.title ?? ''} onChange={(title) => onChange({ title })} />
                        <Meter length={(preview?.title ?? '').length} best={[15, 60]} unit="characters as shown" />
                    </Labeled>
                    <Labeled label="Meta description">
                        <Textarea
                            rows={2}
                            value={seo.description ?? ''}
                            onChange={(event) => onChange({ description: event.target.value })}
                        />
                        <Meter length={(seo.description ?? '').length} best={[80, 160]} unit="characters" />
                    </Labeled>
                    <div className="grid gap-4 sm:grid-cols-2">
                        <Labeled label="Focus keyword">
                            <Input
                                value={seo.focus_keyword ?? ''}
                                onChange={(event) => onChange({ focus_keyword: event.target.value })}
                            />
                        </Labeled>
                        <Labeled label="Schema type" hint="Such as Article, WebPage, Product, FAQPage.">
                            <Input
                                value={seo.schema_type ?? ''}
                                onChange={(event) => onChange({ schema_type: event.target.value })}
                            />
                        </Labeled>
                    </div>
                    <Labeled
                        label="Canonical URL"
                        hint={
                            overriding
                                ? 'Only override this when the page duplicates another one. A path or a full URL.'
                                : 'Set automatically from the site address and this page’s path.'
                        }
                    >
                        <div className="flex gap-2">
                            <Input
                                disabled={!overriding}
                                value={overriding ? (seo.canonical ?? '') : (preview?.automatic_canonical ?? '')}
                                placeholder={preview?.automatic_canonical}
                                onChange={(event) => onChange({ canonical: event.target.value })}
                            />
                            <Button
                                onClick={() => {
                                    if (overriding) {
                                        onChange({ canonical: null });
                                    }
                                    setOverriding(!overriding);
                                }}
                            >
                                {overriding ? 'Use automatic' : 'Override'}
                            </Button>
                        </div>
                    </Labeled>
                    <Labeled label="Robots">
                        <div className="flex flex-wrap gap-x-5 gap-y-2">
                            {robots.map((directive) => (
                                <Checkbox
                                    key={directive}
                                    label={directive}
                                    checked={(seo.robots ?? []).includes(directive)}
                                    onChange={(on) =>
                                        onChange({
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
                </>
            ) : (
                <>
                    {preview && <SocialPreviews preview={preview} />}
                    <Labeled label="Social title" hint="Leave blank to use the SEO title.">
                        <Input
                            value={seo.og_title ?? ''}
                            onChange={(event) => onChange({ og_title: event.target.value })}
                        />
                    </Labeled>
                    <Labeled label="Social description" hint="Leave blank to use the meta description.">
                        <Textarea
                            rows={2}
                            value={seo.og_description ?? ''}
                            onChange={(event) => onChange({ og_description: event.target.value })}
                        />
                    </Labeled>
                    <Labeled
                        label="Social image"
                        hint="1200 × 630 pixels works everywhere. Leave empty to use the featured image, then the site's default."
                    >
                        <MediaPicker value={seo.og_image} onChange={(og_image) => onChange({ og_image })} />
                    </Labeled>
                </>
            )}
        </Card>
    );
}

function Score({ score }: { score: number }) {
    return <Badge tone={score >= 80 ? 'green' : score >= 50 ? 'amber' : 'red'}>SEO score {score}/100</Badge>;
}

function Sparkle() {
    return (
        <svg viewBox="0 0 16 16" className="size-4" fill="currentColor" aria-hidden="true">
            <path d="M6.5 1.5 7.9 5.6 12 7l-4.1 1.4L6.5 12.5 5.1 8.4 1 7l4.1-1.4zM12.5 9.5l.7 2.1 2.1.7-2.1.7-.7 2.1-.7-2.1-2.1-.7 2.1-.7z" />
        </svg>
    );
}

function Tabs<T extends string>({
    value,
    onChange,
    options,
    small,
}: {
    value: T;
    onChange: (value: T) => void;
    options: [T, string][];
    small?: boolean;
}) {
    return (
        <div className="flex w-fit max-w-full flex-wrap gap-1 rounded-lg bg-zinc-100 p-1" role="tablist">
            {options.map(([option, label]) => (
                <button
                    key={option}
                    type="button"
                    role="tab"
                    aria-selected={option === value}
                    onClick={() => onChange(option)}
                    className={`cursor-pointer rounded-md font-medium transition ${small ? 'px-2.5 py-1 text-xs' : 'px-3 py-1.5 text-sm'} ${
                        option === value ? 'bg-white text-zinc-900 shadow-xs' : 'text-zinc-600 hover:text-zinc-900'
                    }`}
                >
                    {label}
                </button>
            ))}
        </div>
    );
}

/** A length against the range search engines show in full. */
function Meter({ length, best: [low, high], unit }: { length: number; best: [number, number]; unit: string }) {
    const tone =
        length === 0 ? 'bg-zinc-300' : length < low ? 'bg-amber-500' : length <= high ? 'bg-emerald-600' : 'bg-red-500';

    return (
        <div className="flex items-center gap-2 text-xs text-zinc-500">
            <div className="h-1 flex-1 overflow-hidden rounded-full bg-zinc-100">
                <div className={`h-full ${tone}`} style={{ width: `${Math.min(100, (length / high) * 100)}%` }} />
            </div>
            <span className="tabular-nums">
                {length} / {high} {unit}
            </span>
        </div>
    );
}

function cut(text: string, limit: number): string {
    if (text.length <= limit) {
        return text;
    }

    const head = text.slice(0, limit);

    return `${head.slice(0, Math.max(head.lastIndexOf(' '), limit - 20)).trimEnd()} …`;
}

function hostOf(url: string): string {
    try {
        return new URL(url).host;
    } catch {
        return url;
    }
}

function Frame({ children, className }: { children: ReactNode; className?: string }) {
    return <div className={`rounded-lg border border-zinc-200 bg-zinc-50 p-4 ${className ?? ''}`}>{children}</div>;
}

export function SearchPreview({ preview }: { preview: Json }) {
    const [device, setDevice] = useState<'desktop' | 'mobile'>('desktop');
    const mobile = device === 'mobile';
    let trail = preview.canonical;

    try {
        const url = new URL(preview.canonical);
        trail = [url.origin, ...url.pathname.split('/').filter(Boolean)].join(' › ');
    } catch {
        // A canonical that is not a URL yet is shown as typed.
    }

    return (
        <Frame>
            <div className="mb-3 flex items-center justify-between gap-3">
                <span className="text-xs font-medium text-zinc-500">How this looks on Google</span>
                <Tabs
                    small
                    value={device}
                    onChange={setDevice}
                    options={[
                        ['desktop', 'Desktop'],
                        ['mobile', 'Mobile'],
                    ]}
                />
            </div>
            <div
                className="rounded-lg bg-white p-4 shadow-xs"
                style={{ maxWidth: mobile ? 380 : 652, fontFamily: 'Arial, sans-serif' }}
            >
                <div className="flex items-center gap-3">
                    <span className="flex size-7 shrink-0 items-center justify-center rounded-full bg-zinc-100 text-xs font-semibold text-zinc-600">
                        {(preview.site_name || '?').charAt(0).toUpperCase()}
                    </span>
                    <span className="min-w-0 leading-tight">
                        <span className="block truncate text-sm text-[#202124]">{preview.site_name}</span>
                        <span className="block truncate text-xs text-[#4d5156]">{trail}</span>
                    </span>
                </div>
                <div
                    className={`mt-2 text-[#1a0dab] ${mobile ? 'line-clamp-2 text-lg leading-snug' : 'truncate text-xl leading-7'}`}
                >
                    {cut(preview.title || 'Untitled', mobile ? 78 : 60)}
                </div>
                <div
                    className={`mt-1 text-sm leading-[1.58] text-[#4d5156] ${mobile ? 'line-clamp-3' : 'line-clamp-2'}`}
                >
                    {cut(preview.description || 'Google will pick a passage from the page.', mobile ? 120 : 160)}
                </div>
            </div>
        </Frame>
    );
}

function SocialPreviews({ preview }: { preview: Json }) {
    const [platform, setPlatform] = useState<Platform>('Facebook');
    const onX = platform === 'X';
    const card = {
        title: (onX ? preview.twitter.title : preview.og.title) || 'Untitled',
        description: (onX ? preview.twitter.description : preview.og.description) ?? '',
        image: onX ? preview.twitter.image : preview.og.image,
        host: hostOf(preview.canonical),
        siteName: preview.site_name,
        summary: onX && preview.twitter.card === 'summary',
    };

    return (
        <Frame>
            <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
                <span className="text-xs font-medium text-zinc-500">How this looks when shared</span>
                <Tabs small value={platform} onChange={setPlatform} options={platforms.map((name) => [name, name])} />
            </div>
            <div className="max-w-[32rem]">
                {platform === 'Facebook' && <FacebookCard {...card} />}
                {platform === 'X' && <XCard {...card} />}
                {platform === 'LinkedIn' && <LinkedInCard {...card} />}
                {platform === 'WhatsApp' && <WhatsAppCard {...card} />}
                {platform === 'Slack' && <SlackCard {...card} />}
            </div>
            <ImageAdvice image={card.image} />
        </Frame>
    );
}

interface SocialCard {
    title: string;
    description: string;
    image: Json;
    host: string;
    siteName: string;
    summary: boolean;
}

/** The share image, cropped to a platform's shape as the platform would crop it. */
function Shot({ image, ratio, className }: { image: Json; ratio: string; className?: string }) {
    return (
        <div className={`overflow-hidden bg-zinc-200 ${className ?? ''}`} style={{ aspectRatio: ratio }}>
            {image ? (
                <img src={image.url} alt="" className="size-full object-cover" />
            ) : (
                <div className="flex size-full items-center justify-center px-3 text-center text-xs text-zinc-500">
                    No image
                </div>
            )}
        </div>
    );
}

function FacebookCard({ title, description, image, host }: SocialCard) {
    return (
        <div
            className="overflow-hidden border border-[#dadde1] bg-[#f0f2f5]"
            style={{ fontFamily: 'Helvetica, Arial, sans-serif' }}
        >
            <Shot image={image} ratio="1.91 / 1" />
            <div className="px-3 py-2.5">
                <div className="truncate text-xs text-[#65676b] uppercase">{host}</div>
                <div className="line-clamp-2 text-base leading-5 font-semibold text-[#050505]">{title}</div>
                <div className="truncate text-sm text-[#65676b]">{description}</div>
            </div>
        </div>
    );
}

function XCard({ title, description, image, host, summary }: SocialCard) {
    if (summary) {
        return (
            <div className="flex overflow-hidden rounded-2xl border border-[#cfd9de] bg-white">
                <Shot image={image} ratio="1 / 1" className="w-32 shrink-0" />
                <div className="flex min-w-0 flex-col justify-center gap-0.5 px-3 text-[15px] leading-5">
                    <div className="truncate text-[#536471]">{host}</div>
                    <div className="truncate text-[#0f1419]">{title}</div>
                    <div className="line-clamp-2 text-[#536471]">{description}</div>
                </div>
            </div>
        );
    }

    return (
        <div>
            <div className="relative overflow-hidden rounded-2xl border border-[#cfd9de]">
                <Shot image={image} ratio="1.91 / 1" />
                <span className="absolute bottom-3 left-3 max-w-[calc(100%-1.5rem)] truncate rounded bg-black/75 px-1.5 py-0.5 text-[13px] text-white">
                    {title}
                </span>
            </div>
            <div className="mt-1 text-[13px] text-[#536471]">From {host}</div>
        </div>
    );
}

function LinkedInCard({ title, image, host }: SocialCard) {
    return (
        <div className="overflow-hidden rounded-lg border border-[#e0dfdc] bg-white">
            <Shot image={image} ratio="1.91 / 1" />
            <div className="bg-[#eef3f8] px-3 py-2">
                <div className="line-clamp-2 text-sm leading-5 font-semibold text-[#000000e6]">{title}</div>
                <div className="truncate text-xs text-[#00000099]">{host}</div>
            </div>
        </div>
    );
}

function WhatsAppCard({ title, description, image, host }: SocialCard) {
    return (
        <div className="w-80 max-w-full rounded-lg bg-[#d9fdd3] p-1 shadow-xs">
            <div className="overflow-hidden rounded-md bg-[#c8ecc2]">
                <Shot image={image} ratio="1.91 / 1" />
                <div className="px-2.5 py-1.5">
                    <div className="line-clamp-2 text-sm leading-5 font-medium text-[#111b21]">{title}</div>
                    <div className="line-clamp-2 text-xs text-[#667781]">{description}</div>
                    <div className="truncate text-xs text-[#667781]">{host}</div>
                </div>
            </div>
            <div className="truncate px-1.5 pt-1 pb-0.5 text-sm text-[#027eb5]">https://{host}</div>
        </div>
    );
}

function SlackCard({ title, description, image, siteName }: SocialCard) {
    return (
        <div className="flex gap-3 bg-white p-3">
            <div className="w-1 shrink-0 rounded-full bg-[#dddddd]" />
            <div className="flex min-w-0 flex-col gap-1 text-[15px] leading-[1.45]">
                <div className="font-bold text-[#1d1c1d]">{siteName}</div>
                <div className="font-bold text-[#1264a3]">{title}</div>
                <div className="line-clamp-3 text-[#1d1c1d]">{description}</div>
                <Shot image={image} ratio="1.91 / 1" className="mt-1 w-80 max-w-full rounded-lg" />
            </div>
        </div>
    );
}

function ImageAdvice({ image }: { image: Json }) {
    if (!image) {
        return (
            <p className="mt-3 text-xs text-amber-700">
                No image will show. Set a social image, a featured image, or a default in SEO settings.
            </p>
        );
    }

    if (!image.width || !image.height) {
        return null;
    }

    const small = image.width < 1200 || image.height < 630;

    return (
        <p className={`mt-3 text-xs ${small ? 'text-amber-700' : 'text-zinc-500'}`}>
            This image is {image.width} × {image.height} pixels.
            {small
                ? ' Use at least 1200 × 630 so it stays sharp as a large card.'
                : ' Platforms crop it to about 1.91:1, so keep the subject in the middle.'}
        </p>
    );
}
