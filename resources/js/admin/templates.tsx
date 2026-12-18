import { createContext, useContext, useMemo, useRef, useState, type ReactNode } from 'react';
import { Input } from './ui';

/** Every variable a title or description template understands. */
export const templateVariables = [
    { name: 'title', label: 'Title', about: 'The title of the page, post or term.' },
    { name: 'sitename', label: 'Site name', about: 'The site name from general settings.' },
    { name: 'tagline', label: 'Tagline', about: 'The site tagline from general settings.' },
    { name: 'sep', label: 'Separator', about: 'The separator chosen here, such as - or |.' },
    {
        name: 'excerpt',
        label: 'Excerpt',
        about: 'The excerpt, or the start of the custom field text when there is none.',
    },
    { name: 'currentyear', label: 'Current year', about: 'The year right now, kept up to date.' },
    { name: 'term', label: 'Term name', about: 'On term pages: the name of the category or tag.' },
    { name: 'taxonomy', label: 'Taxonomy', about: 'On term pages: what the term is, such as Category.' },
    { name: 'term_description', label: 'Term description', about: 'On term pages: the description of the term.' },
];

const known = new Set([...templateVariables.map((variable) => variable.name), 'sitedesc']);
const tag = 'rounded bg-emerald-100 text-emerald-800 shadow-[0_0_0_1px] shadow-emerald-300';
const unknownTag = 'rounded bg-red-100 text-red-700 shadow-[0_0_0_1px] shadow-red-300';

type Insert = (variable: string) => void;

const TargetContext = createContext<{ claim: (insert: Insert) => void } | null>(null);

/** Lets a `VariableList` insert into whichever `TemplateInput` inside it was last focused. */
export function TemplateFields({ children }: { children: (insert: Insert | null) => ReactNode }) {
    const [target, setTarget] = useState<{ insert: Insert } | null>(null);
    const context = useMemo(() => ({ claim: (insert: Insert) => setTarget({ insert }) }), []);

    return <TargetContext.Provider value={context}>{children(target?.insert ?? null)}</TargetContext.Provider>;
}

/** A text input that shows `%variables%` as tags. */
export function TemplateInput({
    value,
    onChange,
    placeholder,
}: {
    value: string;
    onChange: (value: string) => void;
    placeholder?: string;
}) {
    const input = useRef<HTMLInputElement>(null);
    const backdrop = useRef<HTMLDivElement>(null);
    const target = useContext(TargetContext);

    // Reads the field itself: the list keeps this function from when the field was focused.
    const insert: Insert = (variable) => {
        const field = input.current;

        if (!field) {
            return;
        }

        const text = field.value;
        const start = field.selectionStart ?? text.length;
        const before = text.slice(0, start);
        const token = `${before && !before.endsWith(' ') ? ' ' : ''}%${variable}%`;

        onChange(before + token + text.slice(field.selectionEnd ?? start));
        window.requestAnimationFrame(() => {
            field.focus();
            field.setSelectionRange(start + token.length, start + token.length);
        });
    };
    const follow = () => {
        if (backdrop.current && input.current) {
            backdrop.current.scrollLeft = input.current.scrollLeft;
        }
    };

    return (
        <div className="relative rounded-lg bg-white">
            <div
                ref={backdrop}
                aria-hidden="true"
                className="pointer-events-none absolute inset-0 overflow-hidden border border-transparent px-3 py-2 text-sm whitespace-pre text-zinc-900"
            >
                {value.split(/(%[a-z_0-9.]+%)/).map((part, index) =>
                    index % 2 === 1 ? (
                        <span key={index} className={known.has(part.slice(1, -1)) ? tag : unknownTag}>
                            {part}
                        </span>
                    ) : (
                        part
                    ),
                )}
            </div>
            <Input
                ref={input}
                className="relative bg-transparent! text-transparent! caret-zinc-900"
                spellCheck={false}
                value={value}
                placeholder={placeholder}
                onChange={(event) => onChange(event.target.value)}
                onFocus={() => target?.claim(insert)}
                onScroll={follow}
                onKeyUp={follow}
                onInput={follow}
            />
        </div>
    );
}

/** All the variables with what they mean. Each one inserts itself into the field being edited. */
export function VariableList({ insert }: { insert: Insert | null }) {
    return (
        <div className="rounded-lg border border-zinc-200 bg-zinc-50 p-3">
            <p className="mb-2 text-xs text-zinc-500">
                Variables are swapped for real values on each page. Click into a template, then click a variable to add
                it.
            </p>
            <ul className="grid gap-x-4 gap-y-1.5 text-xs sm:grid-cols-2">
                {templateVariables.map((variable) => (
                    <li key={variable.name} className="flex items-baseline gap-2">
                        <button
                            type="button"
                            disabled={!insert}
                            onClick={() => insert?.(variable.name)}
                            className={`shrink-0 cursor-pointer px-1 py-0.5 font-mono disabled:cursor-default ${tag} hover:bg-emerald-200 disabled:hover:bg-emerald-100`}
                        >
                            %{variable.name}%
                        </button>
                        <span className="text-zinc-600">{variable.about}</span>
                    </li>
                ))}
            </ul>
        </div>
    );
}
