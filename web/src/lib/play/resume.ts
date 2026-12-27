export const TURNED_KEY = 'sandfight.turned';

type TurnReload = {
	storage: Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>;
	reload: () => void;
	running: () => boolean;
};

export function createTurnReload({ storage, reload, running }: TurnReload) {
	let usable = true;
	let repeated = false;
	try {
		repeated = storage.getItem(TURNED_KEY) !== null;
		storage.removeItem(TURNED_KEY);
	} catch {
		usable = false;
	}
	let spent = repeated;
	let asked = false;
	const go = () => {
		if (!usable || spent) return false;
		asked = false;
		try {
			storage.setItem(TURNED_KEY, '1');
		} catch {
			usable = false;
			return false;
		}
		spent = true;
		reload();
		return true;
	};
	return {
		repeated,
		turned() {
			spent = false;
			asked = false;
		},
		check(gap: boolean) {
			if (!gap) asked = false;
			else if (running()) asked = usable && !spent;
			else go();
		},
		bridge: { wanted: () => asked, reload: go }
	};
}
