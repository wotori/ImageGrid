import { useEffect } from 'react'
export function useKeys(handle: (event: KeyboardEvent) => boolean) {
	useEffect(() => {
		function keydown(event: KeyboardEvent) {
			if (
				event.defaultPrevented ||
				event.isComposing ||
				event.altKey ||
				(event.target instanceof Element &&
					event.target.closest('input,textarea,select,[contenteditable=true]')) ||
				document.querySelector('[aria-modal=true]')
			)
				return
			if (handle(event)) event.preventDefault()
		}
		window.addEventListener('keydown', keydown)
		return () => window.removeEventListener('keydown', keydown)
	}, [handle])
}
