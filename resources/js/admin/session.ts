import { createContext, useContext, useSyncExternalStore } from 'react';
import type { Json } from './api';

export interface Session {
    user: { id: number; name: string; email: string; role: string };
    capabilities: string[];
    all_capabilities: { name: string; description: string }[];
    post_types: Json[];
    taxonomies: Json[];
    options_pages: Json[];
    general: Json;
    /** Which of the install's websites this admin belongs to. */
    site: {
        slug: string;
        primary: boolean;
        manages_sites: boolean;
        /** The slug of the site whose environments these are. Empty for the first site. */
        master: string;
        /** The name of the environment this is, when it is one. */
        environment: string | null;
    };
    /** The environments this user may switch to. Empty when they may not switch. */
    environments: { slug: string; name: string }[];
    /** The other sites this user may switch to. Empty when they may not switch. */
    sites: { slug: string; name: string }[];
    reload: () => void;
}

export const SessionContext = createContext<Session | null>(null);

export function useSession(): Session {
    const session = useContext(SessionContext);

    if (!session) {
        throw new Error('The admin session has not loaded.');
    }

    return session;
}

export interface SiteLanguage {
    code: string;
    name: string;
}

/** The site's languages, default first. Empty unless several languages are on. */
export function languagesOf(session: Session): SiteLanguage[] {
    const general = session.general;

    if (!general.multilingual) {
        return [];
    }

    const listed: SiteLanguage[] = (general.languages ?? []).filter((language: SiteLanguage) => language.code);
    const fallback = { code: general.language, name: String(general.language).toUpperCase() };
    const first = listed.find((language) => language.code === general.language) ?? fallback;

    return [first, ...listed.filter((language) => language.code !== general.language)].map((language) => ({
        code: language.code,
        name: language.name || language.code.toUpperCase(),
    }));
}

const LANGUAGE_KEY = 'twg-cms.language';
const languageListeners = new Set<() => void>();

/** Chooses the language the admin works in. An empty code means every language. */
export function setWorkingLanguage(code: string): void {
    window.localStorage.setItem(LANGUAGE_KEY, code);
    languageListeners.forEach((listener) => listener());
}

/**
 * The language picked in the header, which lists are narrowed to and new
 * content starts in. Empty for every language, and always empty on a site
 * with one language.
 */
export function useWorkingLanguage(): string {
    const languages = languagesOf(useSession());
    const stored = useSyncExternalStore(
        (listener) => {
            languageListeners.add(listener);

            return () => languageListeners.delete(listener);
        },
        () => window.localStorage.getItem(LANGUAGE_KEY) ?? '',
        () => '',
    );

    return languages.some((language) => language.code === stored) ? stored : '';
}

export function allows(session: Session, capability: string): boolean {
    return session.capabilities.includes('*') || session.capabilities.includes(capability);
}
