interface Props {
  url?: string | null
  name: string
  size?: number
}

export function Avatar({ url, name, size = 96 }: Props) {
  const style = { width: size, height: size }
  if (url) {
    return <img src={url} alt="" style={style} className="shrink-0 rounded-full border border-zinc-700 object-cover" />
  }
  return (
    <div
      aria-hidden="true"
      style={{ ...style, fontSize: size / 2.5 }}
      className="flex shrink-0 items-center justify-center rounded-full border border-zinc-700 bg-zinc-800 font-semibold uppercase text-zinc-300"
    >
      {name.slice(0, 1)}
    </div>
  )
}
