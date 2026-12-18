import { useState } from 'react';
import { api, type Json } from '../api';
import { allows, useSession } from '../session';
import {
    Badge,
    Button,
    Card,
    Checkbox,
    confirmAction,
    formatDate,
    Input,
    Labeled,
    Loading,
    Modal,
    PageHeader,
    Textarea,
    useAction,
    useLoad,
} from '../ui';

/** Moves this browser to another member of the site's family, signed in. */
export async function visitEnvironment(slug: string): Promise<void> {
    window.location.assign((await api('POST', '/site-visits', { site: slug })).url);
}

function Status({ environment }: { environment: Json }) {
    return (
        <span className="flex flex-wrap gap-1.5">
            {!environment.active && <Badge>Off</Badge>}
            {environment.push_request && <Badge tone="amber">Push requested</Badge>}
            {environment.behind && <Badge tone="amber">Live has changed since</Badge>}
            {environment.edited && <Badge>Has its own edits</Badge>}
            {!environment.behind && !environment.edited && <Badge tone="green">Same as live</Badge>}
        </span>
    );
}

/**
 * A site's environments, such as a staging: copies to test in. The site they
 * copy manages them. Inside one, the screen shows where it stands and asks
 * for its edits to go live.
 */
export function Environments() {
    const session = useSession();
    const { data, error, reload } = useLoad('/environments');
    const { run, busy } = useAction();
    const [editing, setEditing] = useState<Json>(null);
    const [asking, setAsking] = useState(false);

    if (!data) {
        return <Loading error={error} />;
    }

    const { master, environments } = data.data;
    const live = master.name || 'the live site';

    if (session.site.environment) {
        const here = environments.find((environment: Json) => environment.slug === session.site.slug);

        if (!here) {
            return <Loading error="This environment is no longer registered." />;
        }

        return (
            <>
                <PageHeader
                    title={here.name}
                    description={`A copy of ${live} to test in. Nothing changed here reaches the live site until someone there pushes it.`}
                />
                <Card title="Where this copy stands">
                    <Status environment={here} />
                    <p className="text-sm text-zinc-600">Last synced from live {formatDate(here.synced_at)}.</p>
                    {here.behind && (
                        <p className="text-sm text-zinc-600">
                            Live has changed since then. Pushing this copy would replace those changes, so sync it first
                            or expect to be asked.
                        </p>
                    )}
                    {here.push_request ? (
                        <div className="flex flex-col gap-2 rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900">
                            <p>
                                {here.push_request.by} asked for a push {formatDate(here.push_request.at)}. It is
                                waiting for someone on the live site.
                            </p>
                            {here.push_request.note && <p className="whitespace-pre-wrap">{here.push_request.note}</p>}
                            {allows(session, 'environments.request') && (
                                <div>
                                    <Button
                                        disabled={busy}
                                        onClick={() =>
                                            void run(() => api('DELETE', '/push-request'), 'Request withdrawn.').then(
                                                reload,
                                            )
                                        }
                                    >
                                        Withdraw request
                                    </Button>
                                </div>
                            )}
                        </div>
                    ) : (
                        allows(session, 'environments.request') && (
                            <div>
                                <Button variant="primary" onClick={() => setAsking(true)}>
                                    Ask to push to live
                                </Button>
                            </div>
                        )
                    )}
                </Card>
                {asking && (
                    <PushRequest
                        onClose={() => setAsking(false)}
                        onSent={() => {
                            setAsking(false);
                            reload();
                        }}
                    />
                )}
            </>
        );
    }

    const manages = allows(session, 'environments.manage');
    const act = (task: () => Promise<unknown>, done: string) =>
        void run(task, done).then((worked) => {
            if (worked) {
                reload();
                session.reload();
            }
        });

    const sync = async (environment: Json) => {
        const agreed = await confirmAction({
            title: `Sync ${environment.name} from live?`,
            message: `This replaces everything in ${environment.name} with the live content. ${
                environment.edited ? 'The edits made there are lost. ' : ''
            }Its users and API keys stay as they are.`,
            confirmLabel: 'Sync from live',
            danger: environment.edited,
        });

        if (agreed) {
            act(() => api('POST', `/environments/${environment.slug}/sync`), `${environment.name} now matches live.`);
        }
    };

    const push = async (environment: Json) => {
        const agreed = await confirmAction({
            title: `Push ${environment.name} to live?`,
            message: environment.behind
                ? `Live has changed since ${environment.name} was last synced. Pushing replaces the live content with ${environment.name}'s, and those newer live changes are lost.`
                : `This replaces the live content with ${environment.name}'s. Live users and API keys stay as they are.`,
            confirmLabel: 'Push to live',
            typed: environment.behind ? environment.slug : undefined,
            danger: true,
        });

        if (agreed) {
            act(
                () => api('POST', `/environments/${environment.slug}/push`, { overwrite: Boolean(environment.behind) }),
                `${environment.name} is now live.`,
            );
        }
    };

    const remove = async (environment: Json) => {
        const agreed = await confirmAction({
            title: `Delete ${environment.name}?`,
            message: 'This deletes the environment with its content and users. The live site keeps everything it has.',
            typed: environment.slug,
            confirmLabel: 'Delete environment',
            danger: true,
        });

        if (agreed) {
            act(() => api('DELETE', `/environments/${environment.slug}`), 'Environment deleted.');
        }
    };

    return (
        <>
            <PageHeader
                title="Environments"
                description={`Copies of ${live} to test in, such as a staging. Each has its own domain, users and API keys. Sync brings the live content into a copy, and push sends a copy's content live.`}
                actions={
                    manages && (
                        <Button variant="primary" onClick={() => setEditing({})}>
                            Add environment
                        </Button>
                    )
                }
            />
            {environments.length === 0 && (
                <Card>
                    <p className="text-sm text-zinc-600">
                        No environments yet. Add one to get a full copy of this site that you can edit and point a test
                        version of the website at, without touching what is live.
                    </p>
                </Card>
            )}
            <div className="flex flex-col gap-4">
                {environments.map((environment: Json) => (
                    <Card
                        key={environment.slug}
                        title={environment.name}
                        actions={
                            manages && (
                                <span className="flex flex-wrap gap-2">
                                    {environment.active && (
                                        <Button
                                            disabled={busy}
                                            onClick={() => void run(() => visitEnvironment(environment.slug))}
                                        >
                                            Open
                                        </Button>
                                    )}
                                    <Button disabled={busy} onClick={() => void sync(environment)}>
                                        Sync from live
                                    </Button>
                                    <Button disabled={busy} variant="primary" onClick={() => void push(environment)}>
                                        Push to live
                                    </Button>
                                    <Button variant="ghost" onClick={() => setEditing(environment)}>
                                        Edit
                                    </Button>
                                    <Button variant="ghost" onClick={() => void remove(environment)}>
                                        Delete
                                    </Button>
                                </span>
                            )
                        }
                    >
                        <Status environment={environment} />
                        <p className="text-sm text-zinc-600">
                            {environment.domains.join(', ')} · last synced {formatDate(environment.synced_at)}
                        </p>
                        {environment.push_request && (
                            <div className="flex flex-col gap-2 rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900">
                                <p>
                                    {environment.push_request.by} asked for this to go live{' '}
                                    {formatDate(environment.push_request.at)}.
                                </p>
                                {environment.push_request.note && (
                                    <p className="whitespace-pre-wrap">{environment.push_request.note}</p>
                                )}
                                {manages && (
                                    <span className="flex gap-2">
                                        <Button
                                            disabled={busy}
                                            variant="primary"
                                            onClick={() => void push(environment)}
                                        >
                                            Approve and push
                                        </Button>
                                        <Button
                                            disabled={busy}
                                            onClick={() =>
                                                act(
                                                    () =>
                                                        api('DELETE', `/environments/${environment.slug}/push-request`),
                                                    'Request declined.',
                                                )
                                            }
                                        >
                                            Decline
                                        </Button>
                                    </span>
                                )}
                            </div>
                        )}
                    </Card>
                ))}
            </div>
            {editing && (
                <EnvironmentForm
                    environment={editing}
                    onClose={() => setEditing(null)}
                    onSaved={() => {
                        setEditing(null);
                        reload();
                        session.reload();
                    }}
                />
            )}
        </>
    );
}

function EnvironmentForm({
    environment,
    onClose,
    onSaved,
}: {
    environment: Json;
    onClose: () => void;
    onSaved: () => void;
}) {
    const existing = Boolean(environment.slug);
    const { run, busy } = useAction();
    const [name, setName] = useState<string>(environment.name ?? 'Staging');
    const [domains, setDomains] = useState<string>((environment.domains ?? []).join('\n'));
    const [frontend, setFrontend] = useState<string>(environment.frontend_url ?? '');
    const [active, setActive] = useState<boolean>(environment.active ?? true);

    const save = () => {
        const body = {
            name,
            domains: domains
                .split(/[\n,]/)
                .map((domain) => domain.trim())
                .filter(Boolean),
            frontend_url: frontend.trim() || null,
            active,
        };

        void run(
            () =>
                existing ? api('PUT', `/environments/${environment.slug}`, body) : api('POST', '/environments', body),
            existing ? 'Environment saved.' : `${name} is ready, as a copy of what is live now.`,
        ).then((worked) => worked && onSaved());
    };

    return (
        <Modal title={existing ? `Edit ${environment.name}` : 'Add environment'} onClose={onClose}>
            <Labeled label="Name" required>
                <Input value={name} maxLength={30} onChange={(event) => setName(event.target.value)} />
            </Labeled>
            <Labeled
                label="Domains"
                required
                hint="One per line, without https://. The environment's admin and API answer on these, so point them at this server."
            >
                <Textarea rows={2} value={domains} onChange={(event) => setDomains(event.target.value)} />
            </Labeled>
            <Labeled
                label="Frontend URL"
                hint="Where the test version of the website lives. Defaults to the first domain."
            >
                <Input value={frontend} onChange={(event) => setFrontend(event.target.value)} />
            </Labeled>
            {existing ? (
                <Checkbox label="Active" checked={active} onChange={setActive} />
            ) : (
                <p className="text-sm text-zinc-600">
                    The environment starts with everything this site has now, including its users and API keys. After
                    that each side keeps its own users, so you can add people here who cannot sign in to live.
                </p>
            )}
            <div className="flex justify-end gap-2">
                <Button onClick={onClose}>Cancel</Button>
                <Button variant="primary" disabled={busy || !name.trim()} onClick={save}>
                    {existing ? 'Save' : busy ? 'Copying…' : 'Create copy'}
                </Button>
            </div>
        </Modal>
    );
}

function PushRequest({ onClose, onSent }: { onClose: () => void; onSent: () => void }) {
    const { run, busy } = useAction();
    const [note, setNote] = useState('');

    return (
        <Modal title="Ask to push to live" onClose={onClose} narrow>
            <Labeled label="What changed" hint="Shown to whoever approves the push on the live site.">
                <Textarea rows={3} value={note} maxLength={1000} onChange={(event) => setNote(event.target.value)} />
            </Labeled>
            <div className="flex justify-end gap-2">
                <Button onClick={onClose}>Cancel</Button>
                <Button
                    variant="primary"
                    disabled={busy}
                    onClick={() =>
                        void run(
                            () => api('POST', '/push-request', { note: note.trim() || null }),
                            'Request sent.',
                        ).then((worked) => worked && onSent())
                    }
                >
                    Send request
                </Button>
            </div>
        </Modal>
    );
}
