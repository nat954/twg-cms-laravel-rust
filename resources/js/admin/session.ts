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

export function allows(session: Session, capability: string): boolean {
    return session.capabilities.includes('*') || session.capabilities.includes(capability);
}
