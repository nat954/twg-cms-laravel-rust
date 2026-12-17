import { createContext, useContext } from 'react';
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
    site: { slug: string; primary: boolean };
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

export function allows(session: Session, capability: string): boolean {
    return session.capabilities.includes('*') || session.capabilities.includes(capability);
}
