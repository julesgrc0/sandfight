export const storedChoice = (key: string): string | null => {
	try {
		return localStorage.getItem(key);
	} catch {
		return null;
	}
};

export const saveChoice = (key: string, value: string): void => {
	try {
		localStorage.setItem(key, value);
	} catch {
		return;
	}
};
