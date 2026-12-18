import { useEffect, useState } from 'react';
import { api, query, type Json } from '../api';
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
    Pager,
    Select,
    Table,
    Textarea,
    useAction,
    useLoad,
} from '../ui';

type Tab = 'settings' | 'lockouts' | 'failures';

const tabs: { id: Tab; label: string }[] = [
    { id: 'settings', label: 'Settings' },
    { id: 'lockouts', label: 'Lockouts' },
    { id: 'failures', label: 'Failed sign-ins' },
];

export function Security() {
    const [tab, setTab] = useState<Tab>('settings');

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title="Security"
                description="Lock out repeated wrong passwords, block addresses, and protect sign-ins and forms with a captcha."
            />
            <div className="flex gap-1 border-b border-zinc-200" role="tablist">
                {tabs.map((item) => (
                    <button
                        key={item.id}
                        type="button"
                        role="tab"
                        aria-selected={tab === item.id}
                        onClick={() => setTab(item.id)}
                        className={`-mb-px cursor-pointer border-b-2 px-3 py-2 text-sm font-medium transition ${
                            tab === item.id
                                ? 'border-emerald-600 text-emerald-800'
                                : 'border-transparent text-zinc-500 hover:text-zinc-800'
                        }`}
                    >
                        {item.label}
                    </button>
                ))}
            </div>
            {tab === 'settings' && <SecuritySettings />}
            {tab === 'lockouts' && <Lockouts />}
            {tab === 'failures' && <Failures />}
        </div>
    );
}

const providers = [
    { value: 'none', label: 'Off' },
    { value: 'recaptcha_v2', label: 'Google reCAPTCHA v2 (checkbox)' },
    { value: 'recaptcha_v3', label: 'Google reCAPTCHA v3 (invisible, scored)' },
    { value: 'turnstile', label: 'Cloudflare Turnstile' },
    { value: 'hcaptcha', label: 'hCaptcha' },
];

function SecuritySettings() {
    const { data, error } = useLoad('/security');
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

    const lockout = settings.lockout;
    const captcha = settings.captcha;
    const setLockout = (patch: Json) => setSettings({ ...settings, lockout: { ...lockout, ...patch } });
    const setCaptcha = (patch: Json) => setSettings({ ...settings, captcha: { ...captcha, ...patch } });
    const number = (value: string) => (value === '' ? 0 : Math.max(0, Math.floor(Number(value))));

    const save = () =>
        run(async () => {
            const response = await api('PUT', '/security', { settings });
            setSettings(response.data);
        }, 'Saved.');

    return (
        <>
            <Card title="Login lockout">
                <Checkbox
                    label="Lock out sign-ins after too many wrong passwords"
                    checked={Boolean(lockout.enabled)}
                    onChange={(enabled) => setLockout({ enabled })}
                />
                <div className="grid gap-4 sm:grid-cols-3">
                    <Labeled label="Lock out after" hint="Wrong passwords in a row.">
                        <Input
                            type="number"
                            min={1}
                            value={lockout.max_failures}
                            onChange={(event) => setLockout({ max_failures: number(event.target.value) })}
                        />
                    </Labeled>
                    <Labeled label="Counted over (minutes)" hint="Older wrong passwords stop counting.">
                        <Input
                            type="number"
                            min={1}
                            value={lockout.window_minutes}
                            onChange={(event) => setLockout({ window_minutes: number(event.target.value) })}
                        />
                    </Labeled>
                    <Labeled label="Lockout lasts (minutes)" hint="0 keeps it until someone unblocks it.">
                        <Input
                            type="number"
                            min={0}
                            value={lockout.duration_minutes}
                            onChange={(event) => setLockout({ duration_minutes: number(event.target.value) })}
                        />
                    </Labeled>
                </div>
                <Labeled label="Lock out">
                    <Select
                        className="max-w-md"
                        value={lockout.lock_by}
                        onChange={(lock_by) => setLockout({ lock_by })}
                    >
                        <option value="ip">The IP address the wrong passwords came from</option>
                        <option value="user">The account being guessed, from every address</option>
                        <option value="both">Both, whichever reaches the limit first</option>
                    </Select>
                </Labeled>
                <Labeled
                    label="Never lock out"
                    hint="One IP address or network per line, such as 203.0.113.7 or 203.0.113.0/24."
                >
                    <Textarea
                        rows={3}
                        className="font-mono"
                        value={(lockout.allowlist ?? []).join('\n')}
                        onChange={(event) => setLockout({ allowlist: event.target.value.split('\n') })}
                    />
                </Labeled>
            </Card>
            <Card title="Captcha">
                <p className="text-sm text-zinc-600">
                    Get keys from your provider and add this site&apos;s domains there. Frontends find the provider and
                    site key in <code className="text-xs">GET /api/v1/site</code> under{' '}
                    <code className="text-xs">captcha</code>, and send the token as{' '}
                    <code className="text-xs">captcha_token</code>.
                </p>
                <div className="grid gap-4 sm:grid-cols-2">
                    <Labeled label="Provider">
                        <Select value={captcha.provider} onChange={(provider) => setCaptcha({ provider })}>
                            {providers.map((provider) => (
                                <option key={provider.value} value={provider.value}>
                                    {provider.label}
                                </option>
                            ))}
                        </Select>
                    </Labeled>
                    {captcha.provider === 'recaptcha_v3' && (
                        <Labeled
                            label="Lowest passing score"
                            hint="From 0.0 (a bot) to 1.0 (a person). 0.5 suits most sites."
                        >
                            <Input
                                type="number"
                                min={0}
                                max={1}
                                step={0.1}
                                value={captcha.min_score}
                                onChange={(event) => setCaptcha({ min_score: Number(event.target.value) })}
                            />
                        </Labeled>
                    )}
                </div>
                {captcha.provider !== 'none' && (
                    <>
                        <div className="grid gap-4 sm:grid-cols-2">
                            <Labeled label="Site key" required>
                                <Input
                                    value={captcha.site_key ?? ''}
                                    onChange={(event) => setCaptcha({ site_key: event.target.value })}
                                />
                            </Labeled>
                            <Labeled
                                label="Secret key"
                                required
                                hint={captcha.has_secret_key ? 'Saved. Leave blank to keep it.' : undefined}
                            >
                                <Input
                                    type="password"
                                    autoComplete="off"
                                    placeholder={captcha.has_secret_key ? '••••••••' : ''}
                                    value={captcha.secret_key ?? ''}
                                    onChange={(event) => setCaptcha({ secret_key: event.target.value })}
                                />
                            </Labeled>
                        </div>
                        <Checkbox
                            label="Ask for it on the admin sign-in"
                            checked={Boolean(captcha.admin)}
                            onChange={(admin) => setCaptcha({ admin })}
                        />
                        <Checkbox
                            label="Require it on frontend sign-ins, sign-ups, and form submissions"
                            checked={Boolean(captcha.frontend)}
                            onChange={(frontend) => setCaptcha({ frontend })}
                        />
                        <p className="text-xs text-zinc-500">
                            Locked out by a wrong key? Run <code>security:unlock --disable-captcha</code> on the server.
                        </p>
                    </>
                )}
            </Card>
            <div className="flex justify-end">
                <Button variant="primary" disabled={busy} onClick={() => void save()}>
                    Save
                </Button>
            </div>
        </>
    );
}

function Lockouts() {
    const [page, setPage] = useState(1);
    const [search, setSearch] = useState('');
    const [onlyActive, setOnlyActive] = useState(true);
    const [blocking, setBlocking] = useState(false);
    const { data, error, reload } = useLoad(
        `/security/lockouts${query({ page, search, active: onlyActive ? 'true' : undefined })}`,
    );
    const { run } = useAction();

    const unblock = async (row: Json) => {
        const agreed = await confirmAction({
            title: 'Unblock?',
            message: `${row.ip ?? row.login} can try signing in again.`,
            confirmLabel: 'Unblock',
        });

        if (agreed) {
            void run(() => api('DELETE', `/security/lockouts/${row.id}`), 'Unblocked.').then(reload);
        }
    };

    return (
        <>
            <div className="flex flex-wrap items-center gap-3">
                <Input
                    className="max-w-xs"
                    placeholder="Search IP or email…"
                    value={search}
                    onChange={(event) => {
                        setSearch(event.target.value);
                        setPage(1);
                    }}
                />
                <Checkbox
                    label="Only current lockouts"
                    checked={onlyActive}
                    onChange={(checked) => {
                        setOnlyActive(checked);
                        setPage(1);
                    }}
                />
                <span className="flex-1" />
                <Button variant="primary" onClick={() => setBlocking(true)}>
                    Block an address
                </Button>
            </div>
            {data ? (
                <>
                    <Table
                        empty={onlyActive ? 'Nobody is locked out.' : 'No lockouts yet.'}
                        rows={data.data}
                        columns={[
                            {
                                label: 'Blocked',
                                render: (row) => (
                                    <div className="flex flex-col">
                                        {row.ip && <code className="text-xs">{row.ip}</code>}
                                        {row.login && <span className="text-xs text-zinc-600">{row.login}</span>}
                                    </div>
                                ),
                            },
                            { label: 'Reason', render: (row) => row.reason },
                            { label: 'Since', render: (row) => formatDate(row.created_at) },
                            {
                                label: 'Until',
                                render: (row) => (row.expires_at ? formatDate(row.expires_at) : 'Unblocked by hand'),
                            },
                            {
                                label: 'Status',
                                render: (row) =>
                                    row.active ? (
                                        <Badge tone="red">Locked out</Badge>
                                    ) : row.released_at ? (
                                        <Badge>Unblocked by {row.released_by}</Badge>
                                    ) : (
                                        <Badge>Expired</Badge>
                                    ),
                            },
                            {
                                label: '',
                                className: 'text-right',
                                render: (row) =>
                                    row.active && (
                                        <Button variant="ghost" onClick={() => void unblock(row)}>
                                            Unblock
                                        </Button>
                                    ),
                            },
                        ]}
                    />
                    <Pager meta={data.meta} onPage={setPage} />
                </>
            ) : (
                <Loading error={error} />
            )}
            {blocking && (
                <BlockForm
                    onClose={() => setBlocking(false)}
                    onDone={() => {
                        setBlocking(false);
                        reload();
                    }}
                />
            )}
        </>
    );
}

function BlockForm({ onClose, onDone }: { onClose: () => void; onDone: () => void }) {
    const [values, setValues] = useState({ ip: '', login: '', reason: '', minutes: '' });
    const { run, busy } = useAction();
    const set = (patch: Partial<typeof values>) => setValues({ ...values, ...patch });

    const save = () =>
        run(async () => {
            await api('POST', '/security/lockouts', {
                ip: values.ip || null,
                login: values.login || null,
                reason: values.reason || null,
                minutes: values.minutes ? Number(values.minutes) : null,
            });
            onDone();
        }, 'Blocked.');

    return (
        <Modal title="Block an address" onClose={onClose}>
            <Labeled label="IP address">
                <Input
                    value={values.ip}
                    placeholder="203.0.113.7"
                    onChange={(event) => set({ ip: event.target.value })}
                />
            </Labeled>
            <Labeled label="Or an email address" hint="Stops that account signing in from anywhere.">
                <Input value={values.login} onChange={(event) => set({ login: event.target.value })} />
            </Labeled>
            <Labeled label="Reason">
                <Input value={values.reason} onChange={(event) => set({ reason: event.target.value })} />
            </Labeled>
            <Labeled label="For how many minutes" hint="Leave blank to block until you unblock it.">
                <Input
                    type="number"
                    min={1}
                    value={values.minutes}
                    onChange={(event) => set({ minutes: event.target.value })}
                />
            </Labeled>
            <div className="flex justify-end gap-2">
                <Button onClick={onClose}>Cancel</Button>
                <Button variant="primary" disabled={busy} onClick={() => void save()}>
                    Block
                </Button>
            </div>
        </Modal>
    );
}

function Failures() {
    const [page, setPage] = useState(1);
    const [search, setSearch] = useState('');
    const { data, error } = useLoad(`/security/login-failures${query({ page, search })}`);

    return (
        <>
            <Input
                className="max-w-xs"
                placeholder="Search IP or email…"
                value={search}
                onChange={(event) => {
                    setSearch(event.target.value);
                    setPage(1);
                }}
            />
            <p className="text-xs text-zinc-500">
                Wrong passwords from the last day that have not led to a lockout yet.
            </p>
            {data ? (
                <>
                    <Table
                        empty="No failed sign-ins."
                        rows={data.data}
                        columns={[
                            { label: 'When', render: (row) => formatDate(row.created_at) },
                            { label: 'IP address', render: (row) => <code className="text-xs">{row.ip}</code> },
                            { label: 'Email', render: (row) => row.login },
                            {
                                label: 'Where',
                                render: (row) => <Badge>{row.surface === 'admin' ? 'Admin' : 'Frontend'}</Badge>,
                            },
                        ]}
                    />
                    <Pager meta={data.meta} onPage={setPage} />
                </>
            ) : (
                <Loading error={error} />
            )}
        </>
    );
}
