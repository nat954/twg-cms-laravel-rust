import { Link } from '@inertiajs/react';
import { useCallback, useEffect, useRef, useState, type DragEvent, type ReactNode } from 'react';
import { api, ApiError, errorMessage, type Json } from '../api';
import { useSession } from '../session';
import {
    Button,
    Card,
    Checkbox,
    confirmAction,
    Input,
    Labeled,
    Loading,
    PageHeader,
    Select,
    Textarea,
    useAction,
    useLoad,
} from '../ui';

type Item =
    | { kind: 'user'; text: string; files: string[] }
    | { kind: 'assistant'; text: string }
    | { kind: 'tool'; id: string; name: string; state: 'running' | 'done' | 'failed' }
    | { kind: 'problem'; text: string };

interface ToolCall {
    id: string;
    name: string;
    input: Json;
}

/** Something handed over with the next message: one file, or a zip and the files it became. */
interface Attachment {
    label: string;
    files: number[];
    archive: string | null;
}

const REMEMBERED = 'twg-cms.assistant.conversation';

function csrfToken(): string {
    const match = /(?:^|; )XSRF-TOKEN=([^;]+)/.exec(document.cookie);

    return match ? decodeURIComponent(match[1]) : '';
}

/** Posts to a path that answers with server-sent events, and hands each one over as it arrives. */
async function stream(
    path: string,
    body: unknown,
    signal: AbortSignal,
    onEvent: (event: string, data: Json) => void,
): Promise<void> {
    const response = await fetch(`/admin/api${path}`, {
        method: 'POST',
        headers: {
            Accept: 'text/event-stream',
            'Content-Type': 'application/json',
            'X-XSRF-TOKEN': csrfToken(),
        },
        credentials: 'same-origin',
        body: JSON.stringify(body),
        signal,
    });

    if (!response.ok || !response.body) {
        const payload: Json = await response.json().catch(() => null);

        throw new ApiError(response.status, payload?.message ?? `Request failed (${response.status})`, payload?.errors);
    }

    const reader = response.body.getReader();
    const decoder = new TextDecoder();
    let buffered = '';

    for (;;) {
        const { done, value } = await reader.read();
        buffered += decoder.decode(value, { stream: !done }).replace(/\r\n/g, '\n');

        let end = buffered.indexOf('\n\n');
        while (end !== -1) {
            const block = buffered.slice(0, end);
            buffered = buffered.slice(end + 2);
            end = buffered.indexOf('\n\n');

            let event = 'message';
            const data: string[] = [];
            for (const line of block.split('\n')) {
                if (line.startsWith('event:')) {
                    event = line.slice(6).trim();
                } else if (line.startsWith('data:')) {
                    data.push(line.slice(5).replace(/^ /, ''));
                }
            }

            if (data.length > 0) {
                let parsed: Json = null;
                try {
                    parsed = JSON.parse(data.join('\n'));
                } catch {
                    parsed = null;
                }
                onEvent(event, parsed);
            }
        }

        if (done) {
            return;
        }
    }
}

/** Turns a saved conversation into what the panel draws. */
function itemsOf(conversation: Json): Item[] {
    const finished = new Map<string, boolean>();
    for (const message of conversation.messages) {
        if (message.role === 'tool') {
            for (const result of message.results) {
                finished.set(result.call_id, result.failed);
            }
        }
    }

    const waiting = new Set<string>((conversation.pending ?? []).map((call: ToolCall) => call.id));
    const items: Item[] = [];

    for (const message of conversation.messages) {
        if (message.role === 'user') {
            items.push({ kind: 'user', text: message.text, files: message.files ?? [] });
        } else if (message.role === 'assistant') {
            if (message.text) {
                items.push({ kind: 'assistant', text: message.text });
            }
            for (const call of message.calls ?? []) {
                if (!waiting.has(call.id)) {
                    items.push({
                        kind: 'tool',
                        id: call.id,
                        name: call.name,
                        state: finished.get(call.id) ? 'failed' : 'done',
                    });
                }
            }
        }
    }

    return items;
}

function readable(tool: string): string {
    const words = tool.replace(/_/g, ' ');

    return words.charAt(0).toUpperCase() + words.slice(1);
}

/** What a tool call is about, in a few words, for the approval card. */
function subject(call: ToolCall): string {
    const input = call.input ?? {};
    const named = input.slug ?? input.id ?? input.name;

    return named === undefined ? readable(call.name) : `${readable(call.name)}: ${named}`;
}

const glyphs = {
    spark: 'M10 3v3M10 14v3M3 10h3M14 10h3M5.5 5.5l2 2M12.5 12.5l2 2M14.5 5.5l-2 2M7.5 12.5l-2 2',
    mic: 'M10 3a2 2 0 0 0-2 2v4.5a2 2 0 0 0 4 0V5a2 2 0 0 0-2-2zM5.5 9.5a4.5 4.5 0 0 0 9 0M10 14v3M7.5 17h5',
    clip: 'M14.5 9.5 9 15a3 3 0 0 1-4.2-4.2l6-6a2 2 0 0 1 2.8 2.8l-5.9 6a1 1 0 0 1-1.4-1.4L11.5 7',
    send: 'M4 10h11M11 5.5 15.5 10 11 14.5',
    stop: 'M6 6h8v8H6z',
    close: 'M5.5 5.5l9 9M14.5 5.5l-9 9',
    plus: 'M10 4.5v11M4.5 10h11',
    trash: 'M4.5 6h11M8 6V4.5h4V6M6 6l.6 9.5h6.8L14 6',
    check: 'M5 10.5 8.5 14 15 6.5',
    cog: 'M10 12.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM10 3v2M10 15v2M3 10h2M15 10h2M5 5l1.4 1.4M13.6 13.6 15 15M5 15l1.4-1.4M13.6 6.4 15 5',
} as const;

export function Glyph({ name, className }: { name: keyof typeof glyphs; className?: string }) {
    return (
        <svg
            viewBox="0 0 20 20"
            className={className ?? 'size-4 shrink-0'}
            fill="none"
            stroke="currentColor"
            strokeWidth="1.6"
            strokeLinecap="round"
            strokeLinejoin="round"
            aria-hidden="true"
        >
            <path d={glyphs[name]} />
        </svg>
    );
}

function IconButton({
    label,
    glyph,
    active,
    disabled,
    onClick,
}: {
    label: string;
    glyph: keyof typeof glyphs;
    active?: boolean;
    disabled?: boolean;
    onClick: () => void;
}) {
    return (
        <button
            type="button"
            title={label}
            aria-label={label}
            aria-pressed={active}
            disabled={disabled}
            onClick={onClick}
            className={`flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-lg transition outline-none focus-visible:ring-3 focus-visible:ring-emerald-600/30 disabled:cursor-not-allowed disabled:opacity-40 ${active ? 'bg-red-600 text-white hover:bg-red-700' : 'text-zinc-500 hover:bg-zinc-100 hover:text-zinc-900'}`}
        >
            <Glyph name={glyph} />
        </button>
    );
}

/** Listens through the microphone, and hands over the words once they are text. */
function useDictation(transcribes: boolean, onText: (text: string) => void) {
    const { toast } = useAction();
    const [state, setState] = useState<'idle' | 'listening' | 'working'>('idle');
    const stopper = useRef<(() => void) | null>(null);

    useEffect(() => () => stopper.current?.(), []);

    const record = async () => {
        if (!navigator.mediaDevices?.getUserMedia || typeof MediaRecorder === 'undefined') {
            toast('This browser cannot record audio.', true);

            return;
        }

        let microphone: MediaStream;
        try {
            microphone = await navigator.mediaDevices.getUserMedia({ audio: true });
        } catch {
            toast('The microphone is not available. Allow it for this site and try again.', true);

            return;
        }

        const recorder = new MediaRecorder(microphone);
        const chunks: Blob[] = [];

        recorder.ondataavailable = (event) => chunks.push(event.data);
        recorder.onstop = () => {
            microphone.getTracks().forEach((track) => track.stop());
            stopper.current = null;

            const recording = new Blob(chunks, { type: recorder.mimeType || 'audio/webm' });
            if (recording.size === 0) {
                setState('idle');

                return;
            }

            const form = new FormData();
            form.append('audio', recording, recording.type.includes('mp4') ? 'recording.mp4' : 'recording.webm');

            setState('working');
            api('POST', '/agent/transcriptions', form)
                .then(
                    (heard) => onText(heard.data.text),
                    (error: unknown) => toast(errorMessage(error), true),
                )
                .finally(() => setState('idle'));
        };

        stopper.current = () => recorder.state !== 'inactive' && recorder.stop();
        recorder.start();
        setState('listening');
    };

    const recognize = () => {
        const browser = window as unknown as Record<string, Json>;
        const Recognition = browser.SpeechRecognition ?? browser.webkitSpeechRecognition;

        if (!Recognition) {
            toast(
                'This browser cannot turn speech into text by itself. Choose a transcription provider in the assistant’s settings.',
                true,
            );

            return;
        }

        const recognition = new Recognition();
        recognition.lang = document.documentElement.lang || navigator.language;
        recognition.continuous = true;
        recognition.interimResults = false;
        recognition.onresult = (event: Json) => {
            for (let index = event.resultIndex; index < event.results.length; index += 1) {
                if (event.results[index].isFinal) {
                    onText(event.results[index][0].transcript);
                }
            }
        };
        recognition.onerror = (event: Json) => {
            if (event.error !== 'aborted' && event.error !== 'no-speech') {
                toast(
                    event.error === 'not-allowed'
                        ? 'The microphone is not available. Allow it for this site and try again.'
                        : 'Speech could not be turned into text.',
                    true,
                );
            }
        };
        recognition.onend = () => {
            stopper.current = null;
            setState('idle');
        };

        stopper.current = () => recognition.stop();
        recognition.start();
        setState('listening');
    };

    const toggle = () => {
        if (state === 'listening') {
            stopper.current?.();
        } else if (state === 'idle') {
            void (transcribes ? record() : recognize());
        }
    };

    return { state, toggle };
}

/** The conversation with the assistant: on the dashboard, and in the drawer on every other screen. */
export function AssistantPanel({ onClose, tall }: { onClose?: () => void; tall?: boolean }) {
    const session = useSession();
    const { run, toast } = useAction();
    const status = useLoad('/agent');
    const conversations = useLoad('/agent/conversations');

    const [id, setId] = useState<number | null>(() => Number(window.localStorage.getItem(REMEMBERED)) || null);
    const [items, setItems] = useState<Item[]>([]);
    const [asked, setAsked] = useState<ToolCall[]>([]);
    const [text, setText] = useState('');
    const [attachments, setAttachments] = useState<Attachment[]>([]);
    const [uploading, setUploading] = useState(0);
    const [working, setWorking] = useState(false);
    const [dragging, setDragging] = useState(false);

    const aborter = useRef<AbortController | null>(null);
    const picker = useRef<HTMLInputElement>(null);
    const bottom = useRef<HTMLDivElement>(null);
    const loaded = useRef<number | null>(null);

    const dictation = useDictation(Boolean(status.data?.data.transcribes), (heard) =>
        setText((current) => (current.trim() ? `${current.trimEnd()} ${heard.trim()}` : heard.trim())),
    );

    const remember = (conversation: number | null) => {
        setId(conversation);
        if (conversation) {
            window.localStorage.setItem(REMEMBERED, String(conversation));
        } else {
            window.localStorage.removeItem(REMEMBERED);
        }
    };

    useEffect(() => {
        if (id === null || loaded.current === id) {
            return;
        }

        loaded.current = id;
        api('GET', `/agent/conversations/${id}`).then(
            (found) => {
                setItems(itemsOf(found.data));
                setAsked(found.data.pending ?? []);
            },
            () => remember(null),
        );
    }, [id]);

    useEffect(() => {
        bottom.current?.scrollIntoView({ block: 'end' });
    }, [items, asked, working]);

    useEffect(() => () => aborter.current?.abort(), []);

    const startOver = () => {
        aborter.current?.abort();
        loaded.current = null;
        remember(null);
        setItems([]);
        setAsked([]);
    };

    const open = (conversation: string) => {
        aborter.current?.abort();
        setItems([]);
        setAsked([]);
        remember(Number(conversation));
    };

    const forget = async () => {
        const sure = await confirmAction({
            title: 'Delete this conversation?',
            message: 'The assistant’s work stays. Only the conversation is removed.',
            confirmLabel: 'Delete',
            danger: true,
        });

        if (sure && id) {
            await run(() => api('DELETE', `/agent/conversations/${id}`));
            startOver();
            conversations.reload();
        }
    };

    /** Follows the assistant as it works, until it finishes, asks, or fails. */
    const follow = async (path: string, body: unknown) => {
        const controller = new AbortController();
        aborter.current = controller;
        setWorking(true);
        setAsked([]);

        let changed = false;

        try {
            await stream(path, body, controller.signal, (event, data) => {
                if (event === 'calling') {
                    setItems((current) => [
                        ...current,
                        { kind: 'tool', id: data.call.id, name: data.call.name, state: 'running' },
                    ]);
                } else if (event === 'called') {
                    changed = changed || data.changed;
                    setItems((current) =>
                        current.map((item) =>
                            item.kind === 'tool' && item.id === data.call_id
                                ? { ...item, state: data.failed ? 'failed' : 'done' }
                                : item,
                        ),
                    );
                } else if (event === 'said') {
                    setItems((current) => [...current, { kind: 'assistant', text: data.text }]);
                } else if (event === 'asked') {
                    setAsked(data.calls.filter((call: ToolCall) => call.name.startsWith('delete_')));
                } else if (event === 'failed') {
                    setItems((current) => [...current, { kind: 'problem', text: data.message }]);
                }
            });
        } catch (error) {
            if (!controller.signal.aborted) {
                setItems((current) => [...current, { kind: 'problem', text: errorMessage(error) }]);
            }
        } finally {
            setWorking(false);
            conversations.reload();
            if (changed) {
                session.reload();
            }
        }
    };

    const send = async () => {
        const said = text.trim();
        if (!said || working || uploading > 0) {
            return;
        }

        let conversation = id;
        if (!conversation) {
            try {
                conversation = (await api('POST', '/agent/conversations')).data.id as number;
            } catch (error) {
                toast(errorMessage(error), true);

                return;
            }
            loaded.current = conversation;
            remember(conversation);
        }

        const handed = attachments;
        setItems((current) => [...current, { kind: 'user', text: said, files: handed.map((file) => file.label) }]);
        setText('');
        setAttachments([]);

        await follow(`/agent/conversations/${conversation}/messages`, {
            text: said,
            files: handed.flatMap((file) => (file.archive ? [] : file.files)),
            archives: handed.flatMap((file) => (file.archive ? [file.archive] : [])),
        });
    };

    const decide = (allowed: boolean) => {
        if (id) {
            void follow(`/agent/conversations/${id}/approvals`, { allowed });
        }
    };

    const attach = (chosen: FileList | File[]) => {
        for (const file of Array.from(chosen)) {
            const form = new FormData();
            form.append('file', file);

            setUploading((count) => count + 1);
            api('POST', '/agent/files', form)
                .then(
                    (kept) => {
                        const archive: string | null = kept.meta.archive;

                        setAttachments((current) => [
                            ...current,
                            {
                                label: archive ? `${archive} (${kept.meta.total} files)` : file.name,
                                files: kept.data.map((staged: Json) => staged.id),
                                archive,
                            },
                        ]);
                    },
                    (error: unknown) => toast(`${file.name}: ${errorMessage(error)}`, true),
                )
                .finally(() => setUploading((count) => count - 1));
        }
    };

    const drop = (event: DragEvent) => {
        event.preventDefault();
        setDragging(false);
        if (event.dataTransfer.files.length > 0) {
            attach(event.dataTransfer.files);
        }
    };

    if (!status.data) {
        return (
            <Frame tall={tall}>
                <Loading error={status.error} />
            </Frame>
        );
    }

    const about = status.data.data;
    const recent: Json[] = conversations.data?.data ?? [];

    return (
        <Frame
            tall={tall}
            dragging={dragging}
            onDragOver={(event) => {
                if (event.dataTransfer.types.includes('Files')) {
                    event.preventDefault();
                    setDragging(true);
                }
            }}
            onDragLeave={() => setDragging(false)}
            onDrop={drop}
        >
            <header className="flex items-center gap-2 border-b border-zinc-100 px-4 py-2.5">
                <span className="flex size-7 shrink-0 items-center justify-center rounded-lg bg-emerald-600 text-white">
                    <Glyph name="spark" />
                </span>
                <div className="min-w-0 flex-1">
                    <h2 className="text-sm font-semibold text-zinc-900">Assistant</h2>
                    {about.ready && (
                        <p className="truncate text-xs text-zinc-500">
                            {about.provider} · {about.model}
                        </p>
                    )}
                </div>
                {recent.length > 0 && (
                    <div className="w-40 shrink-0">
                        <Select value={id ?? ''} aria-label="Conversation" placeholder="Earlier chats" onChange={open}>
                            {recent.map((conversation) => (
                                <option key={conversation.id} value={conversation.id}>
                                    {conversation.title || 'New conversation'}
                                </option>
                            ))}
                        </Select>
                    </div>
                )}
                {id !== null && <IconButton label="Delete this conversation" glyph="trash" onClick={forget} />}
                <IconButton label="New conversation" glyph="plus" onClick={startOver} />
                {about.can_configure && (
                    <Link
                        href="/admin/assistant"
                        title="Assistant settings"
                        aria-label="Assistant settings"
                        className="flex size-9 shrink-0 items-center justify-center rounded-lg text-zinc-500 transition hover:bg-zinc-100 hover:text-zinc-900"
                    >
                        <Glyph name="cog" />
                    </Link>
                )}
                {onClose && <IconButton label="Close" glyph="close" onClick={onClose} />}
            </header>

            <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-4 py-4" aria-live="polite">
                {!about.ready && (
                    <div className="rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900">
                        {about.problem}{' '}
                        {about.can_configure ? (
                            <Link href="/admin/assistant" className="font-medium underline">
                                Set it up
                            </Link>
                        ) : (
                            'Ask an administrator to set it up.'
                        )}
                    </div>
                )}
                {about.ready && items.length === 0 && <Suggestions onPick={setText} />}
                {items.map((item, index) => (
                    <Line key={index} item={item} />
                ))}
                {asked.length > 0 && !working && (
                    <div className="rounded-lg border border-red-200 bg-red-50 p-3">
                        <p className="text-sm font-medium text-red-900">
                            The assistant wants to delete something. Allow it?
                        </p>
                        <ul className="mt-1.5 list-disc pl-5 text-sm text-red-900">
                            {asked.map((call) => (
                                <li key={call.id}>{subject(call)}</li>
                            ))}
                        </ul>
                        <div className="mt-3 flex gap-2">
                            <Button variant="danger" onClick={() => decide(true)}>
                                Allow
                            </Button>
                            <Button onClick={() => decide(false)}>Refuse</Button>
                        </div>
                    </div>
                )}
                {working && (
                    <p className="flex items-center gap-2 text-sm text-zinc-500">
                        <span className="size-2 animate-pulse rounded-full bg-emerald-600" />
                        Working…
                    </p>
                )}
                <div ref={bottom} />
            </div>

            <footer className="border-t border-zinc-100 p-3">
                {(attachments.length > 0 || uploading > 0) && (
                    <div className="mb-2 flex flex-wrap gap-1.5">
                        {attachments.map((file, index) => (
                            <span
                                key={index}
                                className="inline-flex items-center gap-1 rounded-full bg-zinc-100 py-1 pr-1 pl-2.5 text-xs text-zinc-700"
                            >
                                {file.label}
                                <button
                                    type="button"
                                    aria-label={`Remove ${file.label}`}
                                    className="cursor-pointer rounded-full p-0.5 text-zinc-500 hover:bg-zinc-200 hover:text-zinc-900"
                                    onClick={() =>
                                        setAttachments((current) => current.filter((_, other) => other !== index))
                                    }
                                >
                                    <Glyph name="close" className="size-3" />
                                </button>
                            </span>
                        ))}
                        {uploading > 0 && <span className="py-1 text-xs text-zinc-500">Uploading…</span>}
                    </div>
                )}
                <div className="flex items-end gap-1 rounded-xl border border-zinc-300 bg-white p-1.5 shadow-xs transition focus-within:border-emerald-600 focus-within:ring-3 focus-within:ring-emerald-600/15">
                    <input
                        ref={picker}
                        type="file"
                        multiple
                        className="hidden"
                        onChange={(event) => {
                            if (event.target.files) {
                                attach(event.target.files);
                            }
                            event.target.value = '';
                        }}
                    />
                    <IconButton
                        label="Attach files: media, CSV, or a zip"
                        glyph="clip"
                        disabled={!about.ready}
                        onClick={() => picker.current?.click()}
                    />
                    <textarea
                        rows={1}
                        value={text}
                        disabled={!about.ready}
                        placeholder={
                            dictation.state === 'listening'
                                ? 'Listening…'
                                : dictation.state === 'working'
                                  ? 'Writing down what you said…'
                                  : 'Ask for anything you would do in the admin'
                        }
                        aria-label="Message"
                        className="max-h-40 min-h-9 flex-1 resize-none bg-transparent px-1.5 py-2 text-sm text-zinc-900 outline-none placeholder:text-zinc-400 [field-sizing:content]"
                        onChange={(event) => setText(event.target.value)}
                        onKeyDown={(event) => {
                            if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
                                event.preventDefault();
                                void send();
                            }
                        }}
                    />
                    <IconButton
                        label={dictation.state === 'listening' ? 'Stop recording' : 'Speak your message'}
                        glyph={dictation.state === 'listening' ? 'stop' : 'mic'}
                        active={dictation.state === 'listening'}
                        disabled={!about.ready || dictation.state === 'working'}
                        onClick={dictation.toggle}
                    />
                    {working ? (
                        <Button onClick={() => aborter.current?.abort()} aria-label="Stop">
                            <Glyph name="stop" />
                        </Button>
                    ) : (
                        <Button
                            variant="primary"
                            aria-label="Send"
                            disabled={!about.ready || !text.trim() || uploading > 0}
                            onClick={() => void send()}
                        >
                            <Glyph name="send" />
                        </Button>
                    )}
                </div>
            </footer>
        </Frame>
    );
}

function Frame({
    tall,
    dragging,
    children,
    ...handlers
}: {
    tall?: boolean;
    dragging?: boolean;
    children: ReactNode;
    onDragOver?: (event: DragEvent) => void;
    onDragLeave?: () => void;
    onDrop?: (event: DragEvent) => void;
}) {
    return (
        <section
            {...handlers}
            aria-label="Assistant"
            className={`relative flex flex-col bg-white ${tall ? 'h-full' : 'h-[32rem] rounded-xl border border-zinc-200 shadow-xs'}`}
        >
            {children}
            {dragging && (
                <div className="pointer-events-none absolute inset-0 flex items-center justify-center rounded-xl border-2 border-dashed border-emerald-600 bg-emerald-50/90 text-sm font-medium text-emerald-900">
                    Drop files to hand them to the assistant
                </div>
            )}
        </section>
    );
}

function Suggestions({ onPick }: { onPick: (text: string) => void }) {
    const ideas = [
        'Create a post type for team members with a job title and a photo field',
        'Draft a page called “About us” with three short paragraphs',
        'Add the attached photos to the media library',
        'Which entries are still drafts?',
    ];

    return (
        <div className="my-auto flex flex-col items-center gap-3 py-4 text-center">
            <p className="max-w-sm text-sm text-zinc-500">
                Ask for anything you would do in these screens. Type, speak, or hand over files such as images, a CSV,
                or a zip.
            </p>
            <div className="flex flex-wrap justify-center gap-2">
                {ideas.map((idea) => (
                    <button
                        key={idea}
                        type="button"
                        onClick={() => onPick(idea)}
                        className="cursor-pointer rounded-full border border-zinc-200 px-3 py-1.5 text-xs text-zinc-700 transition hover:border-emerald-600 hover:text-emerald-800"
                    >
                        {idea}
                    </button>
                ))}
            </div>
        </div>
    );
}

function Line({ item }: { item: Item }) {
    switch (item.kind) {
        case 'user':
            return (
                <div className="ml-auto flex max-w-[85%] flex-col items-end gap-1">
                    <p className="rounded-2xl rounded-br-md bg-emerald-700 px-3.5 py-2 text-sm whitespace-pre-wrap text-white">
                        {item.text}
                    </p>
                    {item.files.map((file) => (
                        <span key={file} className="rounded-full bg-zinc-100 px-2.5 py-1 text-xs text-zinc-600">
                            {file.replace(/ \((file \d+|zip archive), .*\)$/, '')}
                        </span>
                    ))}
                </div>
            );
        case 'assistant':
            return (
                <p className="max-w-[90%] rounded-2xl rounded-bl-md bg-zinc-100 px-3.5 py-2 text-sm whitespace-pre-wrap text-zinc-900">
                    {item.text}
                </p>
            );
        case 'tool':
            return (
                <p className="flex items-center gap-2 text-xs text-zinc-500">
                    {item.state === 'running' && <span className="size-2 animate-pulse rounded-full bg-amber-500" />}
                    {item.state === 'done' && <Glyph name="check" className="size-3.5 text-emerald-700" />}
                    {item.state === 'failed' && <Glyph name="close" className="size-3.5 text-red-600" />}
                    {readable(item.name)}
                    {item.state === 'failed' && ' was not done'}
                </p>
            );
        case 'problem':
            return (
                <p className="rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm whitespace-pre-wrap text-red-800">
                    {item.text}
                </p>
            );
    }
}

/** The assistant beside whatever screen is open. */
export function AssistantDrawer({ onClose }: { onClose: () => void }) {
    useEffect(() => {
        const close = (event: KeyboardEvent) => event.key === 'Escape' && onClose();
        window.addEventListener('keydown', close);

        return () => window.removeEventListener('keydown', close);
    }, [onClose]);

    return (
        <aside className="fixed inset-y-0 right-0 z-30 w-full max-w-md border-l border-zinc-200 shadow-2xl">
            <AssistantPanel tall onClose={onClose} />
        </aside>
    );
}

const BROWSER = 'browser';

export function AssistantSettings() {
    const { data, error } = useLoad('/agent/settings');
    const [settings, setSettings] = useState<Json>(null);
    const [keys, setKeys] = useState<Record<string, string>>({});
    const [models, setModels] = useState<string[]>([]);
    const { run, busy } = useAction();

    useEffect(() => {
        if (data) {
            setSettings(data.data);
        }
    }, [data]);

    const provider = settings?.provider ?? '';

    useEffect(() => setModels([]), [provider]);

    const save = useCallback(async () => {
        const connections: Json = {};
        for (const listed of settings.providers) {
            connections[listed.id] = { base_url: listed.base_url, api_key: keys[listed.id] || undefined };
        }

        const saved = await api('PUT', '/agent/settings', { settings: { ...settings, connections } });
        setSettings(saved.data);
        setKeys({});
    }, [settings, keys]);

    if (!settings) {
        return <Loading error={error} />;
    }

    const set = (patch: Json) => setSettings({ ...settings, ...patch });
    const providers: Json[] = settings.providers;
    const chosen = providers.find((listed) => listed.id === provider);
    const listener = providers.find((listed) => listed.id === settings.transcription_provider);
    const setConnection = (id: string, patch: Json) =>
        set({ providers: providers.map((listed) => (listed.id === id ? { ...listed, ...patch } : listed)) });

    const connection = (listed: Json) => (
        <>
            {(listed.needs_key || listed.id === 'custom') && (
                <Labeled
                    label="API key"
                    hint={
                        listed.has_key
                            ? 'A key is saved. Type a new one to replace it.'
                            : 'Stored encrypted, and never shown again.'
                    }
                >
                    <Input
                        type="password"
                        autoComplete="off"
                        value={keys[listed.id] ?? ''}
                        placeholder={listed.has_key ? '••••••••••••' : ''}
                        onChange={(event) => setKeys({ ...keys, [listed.id]: event.target.value })}
                    />
                </Labeled>
            )}
            <Labeled
                label="Address"
                hint={
                    listed.id === 'ollama'
                        ? 'Where Ollama runs. From inside Docker, your own computer is http://host.docker.internal:11434.'
                        : 'Leave blank unless you use a proxy or your own server.'
                }
            >
                <Input
                    value={listed.base_url}
                    placeholder={listed.default_base_url ?? 'https://…/v1'}
                    onChange={(event) => setConnection(listed.id, { base_url: event.target.value })}
                />
            </Labeled>
        </>
    );

    const origin = window.location.origin;

    return (
        <div className="flex flex-col gap-4">
            <PageHeader
                title="AI assistant"
                description="The assistant on the dashboard, and the AI tools people connect from elsewhere."
                actions={
                    <Button variant="primary" disabled={busy} onClick={() => void run(save, 'Saved.')}>
                        Save
                    </Button>
                }
            />
            {settings.problem && (
                <div className="rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900">
                    {settings.problem}
                </div>
            )}
            <Card title="Model">
                <div className="grid gap-4 sm:grid-cols-2">
                    <Labeled label="Provider" hint="Whose model does the assistant’s thinking.">
                        <Select value={provider} onChange={(value) => set({ provider: value, model: '' })}>
                            {providers.map((listed) => (
                                <option key={listed.id} value={listed.id}>
                                    {listed.name}
                                </option>
                            ))}
                        </Select>
                    </Labeled>
                    {chosen && (
                        <Labeled
                            label="Model"
                            hint={
                                chosen.default_model
                                    ? `Leave blank for ${chosen.default_model}.`
                                    : 'The model’s name, as the provider writes it.'
                            }
                        >
                            <div className="flex gap-2">
                                {models.length > 0 ? (
                                    <Select value={settings.model} onChange={(model) => set({ model })}>
                                        <option value="">{chosen.default_model ?? 'Choose…'}</option>
                                        {models.map((model) => (
                                            <option key={model} value={model}>
                                                {model}
                                            </option>
                                        ))}
                                    </Select>
                                ) : (
                                    <Input
                                        value={settings.model}
                                        placeholder={chosen.default_model ?? ''}
                                        onChange={(event) => set({ model: event.target.value })}
                                    />
                                )}
                                <Button
                                    disabled={busy}
                                    title="Save first, so the provider is asked with the key above."
                                    onClick={() =>
                                        void run(async () => {
                                            await save();
                                            setModels((await api('GET', `/agent/models?provider=${provider}`)).data);
                                        })
                                    }
                                >
                                    Load models
                                </Button>
                            </div>
                        </Labeled>
                    )}
                    {chosen && connection(chosen)}
                </div>
            </Card>
            <Card title="Voice">
                <div className="grid gap-4 sm:grid-cols-2">
                    <Labeled
                        label="Turn speech into text with"
                        hint="The browser’s own recognition is free but only some browsers have it. A provider works everywhere."
                    >
                        <Select
                            value={settings.transcription_provider}
                            onChange={(value) => set({ transcription_provider: value, transcription_model: '' })}
                        >
                            <option value={BROWSER}>The browser</option>
                            {providers
                                .filter((listed) => listed.transcription_model)
                                .map((listed) => (
                                    <option key={listed.id} value={listed.id}>
                                        {listed.name}
                                    </option>
                                ))}
                        </Select>
                    </Labeled>
                    {listener && (
                        <Labeled label="Transcription model" hint={`Leave blank for ${listener.transcription_model}.`}>
                            <Input
                                value={settings.transcription_model}
                                placeholder={listener.transcription_model}
                                onChange={(event) => set({ transcription_model: event.target.value })}
                            />
                        </Labeled>
                    )}
                    {listener && listener.id !== provider && connection(listener)}
                </div>
            </Card>
            <Card title="Behaviour">
                <Checkbox
                    label="Ask before the assistant deletes anything"
                    checked={settings.confirm_deletions}
                    onChange={(confirm_deletions) => set({ confirm_deletions })}
                />
                <Labeled
                    label="Extra instructions"
                    hint="House rules the assistant follows on this site, such as tone of voice or naming."
                >
                    <Textarea
                        value={settings.instructions}
                        onChange={(event) => set({ instructions: event.target.value })}
                    />
                </Labeled>
            </Card>
            <Card title="Connect your own AI tools">
                <p className="text-sm text-zinc-600">
                    Claude Code and other tools that speak MCP can use the same tools as the assistant, with the
                    permissions of whoever owns the key. Each person creates their own key on the{' '}
                    <Link href="/admin/api-keys" className="font-medium text-emerald-700 hover:underline">
                        API keys
                    </Link>{' '}
                    screen with the “Connect AI tools over MCP” ability.
                </p>
                <Labeled label="MCP server address">
                    <code className="rounded bg-zinc-100 p-3 text-sm break-all select-all">{origin}/api/mcp</code>
                </Labeled>
                <Labeled label="Add it to Claude Code">
                    <code className="rounded bg-zinc-100 p-3 text-sm break-all select-all">
                        claude mcp add --transport http twg-cms {origin}/api/mcp --header &quot;Authorization: Bearer
                        YOUR_KEY&quot;
                    </code>
                </Labeled>
                <Labeled
                    label="Hand it files"
                    hint="A zip is unpacked on the server. The tool then finds the files with list_files and adds them to the media library with add_files_to_media."
                >
                    <code className="rounded bg-zinc-100 p-3 text-sm break-all select-all">
                        curl -H &quot;Authorization: Bearer YOUR_KEY&quot; -F file=@photos.zip {origin}/api/mcp/files
                    </code>
                </Labeled>
            </Card>
        </div>
    );
}
